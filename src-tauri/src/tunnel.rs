//! VPS tunnel runner — the counterpart of Gemuse's VPS/SSH tunnel.
//!
//! One active tunnel shared by every account:
//!   - `ssh` mode: `ssh.exe -F none -N -T -D 127.0.0.1:<local>` (password via
//!     the `--ssh-askpass` helper, private key via `-i`, or ssh-agent), with
//!     host-key prompt interception and a known_hosts file in the app data
//!     folder;
//!   - `socks`/`http` mode: the existing local relay (`relay.rs`) facing the
//!     profile's upstream proxy, so all Muse views get one SOCKS5 port.
//!
//! Status is pushed to the UI as `vps:status-changed`; a pending SSH host-key
//! question is pushed as `vps:hostkey-prompt` and answered by
//! `vps_answer_hostkey`.

use crate::proxy::{Kind, Upstream};
use crate::relay;
use crate::vps::{VpsAuth, VpsMode, VpsProfile};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::watch;

/// How long a `connect` waits for the local SOCKS port to answer before it
/// reports an error (SSH handshake + auth + forwarding setup).
const READY_TIMEOUT: Duration = Duration::from_secs(20);
/// Where the askpass helper writes the host-key prompt text so the UI can show
/// the fingerprint to the user.
const PROMPT_TEXT_FILE: &str = "prompt.txt";
/// Where the UI's decision (`yes` / `no`) is written for the askpass helper.
const ANSWER_FILE: &str = "answer.txt";

// ---------------------------------------------------------------------------
// --ssh-askpass helper
// ---------------------------------------------------------------------------

/// Runs the `--ssh-askpass` helper and returns the process exit code.
///
/// OpenSSH runs this program instead of reading from the terminal (we always
/// run ssh without a console). Password prompts are answered from
/// `MUSECORE_SSH_SECRET`; yes/no prompts (host-key confirmation) are written
/// as a prompt file for the UI and wait for the UI's answer in the answer
/// file, or return "no" when no answer arrives within `ASKPASS_DECISION_WAIT`.
///
/// Never runs the GUI: `main()` calls this before building Tauri.
pub fn run_ssh_askpass() -> i32 {
    // OpenSSH passes the prompt as the first argument (after the program
    // name) in recent versions; older ones only pass it on stdin. When we are
    // run by hand as `musecore --ssh-askpass <prompt>` the flag comes first.
    let mut args = std::env::args().skip(1);
    let first = args.next().unwrap_or_default();
    let prompt = if first == "--ssh-askpass" {
        args.next().unwrap_or_default()
    } else {
        first
    };
    let prompt_from_stdin = || {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        text
    };
    let prompt = if prompt.is_empty() { prompt_from_stdin() } else { prompt };
    let state_dir = std::env::var_os("MUSECORE_ASKPASS_DIR").map(PathBuf::from);
    let decision_dir = state_dir.clone().unwrap_or_else(std::env::temp_dir);

    let is_yesno = prompt.contains("(yes/no")
        || prompt.contains("yes/no")
        || prompt.contains("fingerprint")
        || prompt.contains("authenticity");
    if is_yesno {
        // Prompt file is watched by the tunnel runner; answer file is written
        // by `vps_answer_hostkey` (or a fallback "no" after the wait).
        if let Some(dir) = &state_dir {
            let _ = fs::write(dir.join(PROMPT_TEXT_FILE), prompt.as_bytes());
        }
        let answer_path = decision_dir.join(ANSWER_FILE);
        let _ = fs::remove_file(&answer_path);
        let started = Instant::now();
        let fallback = Duration::from_secs(60);
        loop {
            if let Ok(answer) = fs::read_to_string(&answer_path) {
                let _ = fs::remove_file(&answer_path);
                let yes = answer.trim().eq_ignore_ascii_case("yes");
                println!("{}", if yes { "yes" } else { "no" });
                return 0;
            }
            if started.elapsed() >= fallback {
                println!("no");
                return 0;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // Password prompt (or any other secret question): print the stored secret.
    let secret = std::env::var("MUSECORE_SSH_SECRET").unwrap_or_default();
    if secret.is_empty() {
        return 1;
    }
    println!("{secret}");
    0
}

/// Whether this process was started as the OpenSSH askpass helper: either the
/// explicit `--ssh-askpass` flag or the helper environment our tunnel puts on
/// the ssh child (OpenSSH runs `SSH_ASKPASS <prompt>` with no flag, inheriting
/// that environment).
pub fn is_askpass_invocation() -> bool {
    if std::env::args().skip(1).any(|a| a == "--ssh-askpass") {
        return true;
    }
    std::env::var_os("MUSECORE_ASKPASS_DIR").is_some()
}

/// Writes `value` into the answer file the askpass helper is polling.
pub fn write_hostkey_answer(askpass_dir: &Path, accept: bool) -> std::io::Result<()> {
    fs::write(askpass_dir.join(ANSWER_FILE), if accept { "yes" } else { "no" })
}

// ---------------------------------------------------------------------------
// Status model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Off,
    Connecting,
    Online,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStatus {
    pub state: State,
    pub profile_id: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub error: Option<String>,
}

impl Default for TunnelStatus {
    fn default() -> Self {
        Self { state: State::Off, profile_id: None, host: None, port: None, error: None }
    }
}

impl TunnelStatus {
    pub fn is_online(&self) -> bool {
        self.state == State::Online
    }

    /// Local SOCKS5 port the account views should use while online.
    pub fn socks_port(&self) -> Option<u16> {
        self.is_online().then_some(self.port).flatten()
    }

    /// Status of a profile that has no runner yet (or was stopped).
    pub fn off(profile_id: &str) -> Self {
        Self {
            state: State::Off,
            profile_id: Some(profile_id.to_string()),
            host: None,
            port: None,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostkeyPrompt {
    pub profile_id: String,
    pub host: String,
    pub prompt: String,
}

/// Pending host-key question: the ssh process is blocked in its askpass helper
/// until `vps_answer_hostkey` writes the decision file.
struct PendingHostkey {
    askpass_dir: PathBuf,
    prompt: HostkeyPrompt,
}

/// Active backend of the tunnel.
enum Backend {
    Ssh { child: Child },
    Xray { child: Child },
    Relay { shutdown: watch::Sender<bool>, _upstream: Upstream },
}

/// Backoff steps (seconds) between automatic reconnect attempts. The last
/// step repeats until the tunnel comes back online (Gemuse: 2, 5, 10, 20).
const BACKOFF_SECS: [u64; 4] = [2, 5, 10, 20];
/// A wall-clock gap between supervisor ticks larger than this means the PC
/// slept/resumed (the supervisor ticks once a second).
const WAKE_GAP: Duration = Duration::from_secs(30);

/// Reconnect delay after the `failures`-th consecutive failed attempt.
fn backoff_for(failures: u32) -> Duration {
    let index = (failures as usize).min(BACKOFF_SECS.len() - 1);
    Duration::from_secs(BACKOFF_SECS[index])
}

/// The local SOCKS port answers TCP? (health check for the active tunnel).
pub fn port_listening(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_secs(2),
    )
    .is_ok()
}

/// Wall-clock gap detector: `SystemTime` keeps ticking through sleep, while
/// `Instant` stops on Windows. A jump of at least `threshold_ms` means the PC
/// slept; a backwards clock change is treated as suspicious as well.
pub fn wake_gap_exceeded(now_wall: SystemTime, last_wall: SystemTime, threshold_ms: u64) -> bool {
    match now_wall.duration_since(last_wall) {
        Ok(elapsed) => elapsed.as_millis() as u64 >= threshold_ms,
        Err(_) => true,
    }
}

/// The profile setting "Sambungkan otomatis & tetap aktif di latar belakang".
fn profile_auto_connect(app: &AppHandle) -> bool {
    app.try_state::<crate::Vps>()
        .map(|s| s.0.lock().expect("vps store poisoned").auto_connect())
        .unwrap_or(false)
}

/// Profile id + decrypted secret + the profile's autoConnect flag.
fn profile_target(app: &AppHandle, profile_id: &str) -> Option<(VpsProfile, Option<String>, bool)> {
    let state = app.try_state::<crate::Vps>()?;
    let store = state.0.lock().expect("vps store poisoned");
    let profile = store.get(profile_id)?.clone();
    let secret = store.secret(&profile.id);
    let auto = store.auto_connect();
    Some((profile, secret, auto))
}

/// Live tunnel state shared by the commands and background watchers.
pub struct Runner {
    status: Mutex<TunnelStatus>,
    backend: Mutex<Option<Backend>>,
    pending_hostkey: Mutex<Option<PendingHostkey>>,
    /// Bumped on every connect/disconnect so stale watchers/retries stop.
    generation: AtomicU64,
    /// Set once a tunnel ever reached `online` (a later unexpected drop then
    /// starts the auto-reconnect series).
    had_online: AtomicBool,
    /// The user/auto-connect asked for the tunnel; cleared by an explicit
    /// disconnect (and quit) so the supervisor stops retrying.
    desired: AtomicBool,
    /// Profile setting "Sambungkan otomatis & tetap aktif di latar belakang":
    /// also retries failures that happen before the first online.
    auto_retry: AtomicBool,
    /// Consecutive failed connect attempts (selects the backoff step).
    failures: AtomicU32,
    /// Earliest time the supervisor may reconnect (None = not scheduled).
    next_attempt: Mutex<Option<Instant>>,
    /// Serializes connect attempts (user command vs auto-reconnect).
    connect_lock: tokio::sync::Mutex<()>,
}

impl Default for Runner {
    fn default() -> Self {
        Self {
            status: Mutex::new(TunnelStatus::default()),
            backend: Mutex::new(None),
            pending_hostkey: Mutex::new(None),
            generation: AtomicU64::new(0),
            had_online: AtomicBool::new(false),
            desired: AtomicBool::new(false),
            auto_retry: AtomicBool::new(false),
            failures: AtomicU32::new(0),
            next_attempt: Mutex::new(None),
            connect_lock: tokio::sync::Mutex::new(()),
        }
    }
}

impl Runner {
    pub fn status(&self) -> TunnelStatus {
        self.status.lock().expect("tunnel status poisoned").clone()
    }

    pub fn set_status(&self, app: &AppHandle, status: TunnelStatus) {
        *self.status.lock().expect("tunnel status poisoned") = status.clone();
        let _ = app.emit("vps:status-changed", &status);
        // The profile's tunnel coming online/offline moves its accounts to the
        // VPS route or back to the pool route: their default timezone (from the
        // route's exit country) follows that flip.
        if let Some(id) = status.profile_id.as_deref() {
            crate::timezone::apply_accounts_for_vps(app, id);
        }
        // Online ? offline flips reopen the accounts assigned to this profile.
        crate::route::sync_route(app, &status);
    }

    #[allow(dead_code)]
    pub fn pending_prompt(&self) -> Option<HostkeyPrompt> {
        self.pending_hostkey
            .lock()
            .expect("tunnel prompt poisoned")
            .as_ref()
            .map(|p| p.prompt.clone())
    }

    /// Marks a user/auto connect: fresh retry series, desired on. `auto_retry`
    /// mirrors the profile's "autoConnect" setting at connect time.
    pub fn note_connect_intent(&self, auto_retry: bool) {
        self.desired.store(true, Ordering::SeqCst);
        self.auto_retry.store(auto_retry, Ordering::SeqCst);
        self.failures.store(0, Ordering::SeqCst);
        *self.next_attempt.lock().expect("tunnel retry poisoned") = None;
    }

    /// The tunnel should be retried after an error/drop: the user still wants
    /// it up, and it either was online before or `autoConnect` is on.
    fn wants_retry(&self) -> bool {
        self.desired.load(Ordering::SeqCst)
            && (self.had_online.load(Ordering::SeqCst) || self.auto_retry.load(Ordering::SeqCst))
    }

    /// Records a failed attempt: bumps the backoff step and schedules the next
    /// try (only matters while `wants_retry`).
    fn schedule_retry(&self) {
        let tries = self.failures.fetch_add(1, Ordering::SeqCst);
        *self.next_attempt.lock().expect("tunnel retry poisoned") =
            Some(Instant::now() + backoff_for(tries));
    }

    fn retry_due(&self) -> bool {
        self.wants_retry()
            && self
                .next_attempt
                .lock()
                .expect("tunnel retry poisoned")
                .is_some_and(|at| Instant::now() >= at)
    }

    fn retry_now(&self) {
        *self.next_attempt.lock().expect("tunnel retry poisoned") = Some(Instant::now());
    }

    fn reset_retry(&self) {
        self.desired.store(false, Ordering::SeqCst);
        self.had_online.store(false, Ordering::SeqCst);
        self.auto_retry.store(false, Ordering::SeqCst);
        self.failures.store(0, Ordering::SeqCst);
        *self.next_attempt.lock().expect("tunnel retry poisoned") = None;
    }

    /// The "autoConnect" switch was toggled in the UI. While a user wants the
    /// tunnel and it is in `error`, turning the switch on schedules a retry.
    pub fn set_auto_retry(&self, enabled: bool) {
        self.auto_retry.store(enabled, Ordering::SeqCst);
        if enabled
            && self.desired.load(Ordering::SeqCst)
            && self.status().state == State::Error
            && self.next_attempt.lock().expect("tunnel retry poisoned").is_none()
        {
            self.retry_now();
        }
    }
}

/// Every tunnel runner, one per VPS profile (`profileId -> Runner`).
///
/// Each profile owns its own `ssh.exe`/relay child and local SOCKS port, so an
/// unlocked VPS can be shared by any number of accounts and an account can be
/// bound to a specific profile. A profile gets a runner the first time it is
/// connected and keeps it (status `off` when stopped).
pub struct Tunnel(pub Arc<Tunnels>);

impl Default for Tunnel {
    fn default() -> Self {
        Self(Arc::new(Tunnels::default()))
    }
}

#[derive(Default)]
pub struct Tunnels {
    runners: Mutex<HashMap<String, Arc<Runner>>>,
}

impl Tunnels {
    pub fn get_or_create(&self, profile_id: &str) -> Arc<Runner> {
        let mut runners = self.runners.lock().expect("tunnels poisoned");
        runners
            .entry(profile_id.to_string())
            .or_insert_with(|| Arc::new(Runner::default()))
            .clone()
    }

    pub fn get(&self, profile_id: &str) -> Option<Arc<Runner>> {
        self.runners.lock().expect("tunnels poisoned").get(profile_id).cloned()
    }

    /// Drops a throwaway runner (e.g. after a "Tes koneksi" tunnel).
    pub fn remove(&self, profile_id: &str) {
        self.runners.lock().expect("tunnels poisoned").remove(profile_id);
    }

    pub fn status_of(&self, profile_id: &str) -> TunnelStatus {
        self.get(profile_id)
            .map(|r| r.status())
            .unwrap_or_else(|| TunnelStatus::off(profile_id))
    }

    pub fn all(&self) -> Vec<(String, Arc<Runner>)> {
        self.runners
            .lock()
            .expect("tunnels poisoned")
            .iter()
            .map(|(id, r)| (id.clone(), r.clone()))
            .collect()
    }

    /// Latest statuses of every profile that ever started a runner.
    pub fn statuses(&self) -> Vec<TunnelStatus> {
        self.runners
            .lock()
            .expect("tunnels poisoned")
            .values()
            .map(|r| r.status())
            .collect()
    }

}

// ---------------------------------------------------------------------------
// Ports / ssh.exe discovery
// ---------------------------------------------------------------------------

/// Picks a free localhost port when the profile asks for `0` (automatic).
pub fn free_local_port() -> Option<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    listener.local_addr().ok().map(|a| a.port())
}

/// Whether a localhost port can be bound right now.
fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Resolves the local port: the profile's fixed port (must be free unless it is
/// our own already-bound relay) or a fresh free port for `0`.
fn resolve_local_port(profile: &VpsProfile) -> Result<u16, String> {
    if profile.local_port == 0 {
        return free_local_port().ok_or_else(|| "tidak ada port lokal yang bebas".to_string());
    }
    if port_is_free(profile.local_port) {
        Ok(profile.local_port)
    } else {
        Err(format!("port lokal {} sedang dipakai", profile.local_port))
    }
}

/// Path to Windows' built-in OpenSSH client.
#[cfg(windows)]
fn ssh_exe() -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("OpenSSH").join("ssh.exe")
}

#[cfg(not(windows))]
fn ssh_exe() -> PathBuf {
    PathBuf::from("ssh")
}

fn ssh_available(path: &Path) -> bool {
    path.is_file()
}

// ---------------------------------------------------------------------------
// Upstream / route helpers
// ---------------------------------------------------------------------------

/// Upstream proxy for `socks`/`http` profiles (none for `ssh`/`vless`/`vmess`).
pub fn upstream_of(profile: &VpsProfile, secret: Option<&str>) -> Option<Upstream> {
    match profile.mode {
        VpsMode::Ssh | VpsMode::Vless | VpsMode::Vmess => None,
        VpsMode::Socks => Some(Upstream {
            kind: Kind::Socks5,
            host: profile.host.clone(),
            port: profile.port,
            username: (!profile.user.is_empty()).then(|| profile.user.clone()),
            password: secret.filter(|s| !s.is_empty()).map(str::to_string),
        }),
        VpsMode::Http => Some(Upstream {
            kind: Kind::Http,
            host: profile.host.clone(),
            port: profile.port,
            username: (!profile.user.is_empty()).then(|| profile.user.clone()),
            password: secret.filter(|s| !s.is_empty()).map(str::to_string),
        }),
    }
}

/// Arguments for `ssh.exe` (Gemuse-style hardening: no config, no agent
/// forwarding, fail if the local port cannot be forwarded, keepalives, and
/// only one password prompt). `known_hosts` lives in the app data folder.
fn ssh_args(profile: &VpsProfile, local_port: u16, known_hosts: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-F".into(),
        "none".into(),
        "-N".into(),
        "-T".into(),
        "-D".into(),
        format!("127.0.0.1:{local_port}"),
        "-o".into(),
        "ExitOnForwardFailure=yes".into(),
        "-o".into(),
        "ConnectTimeout=15".into(),
        "-o".into(),
        "TCPKeepAlive=yes".into(),
        "-o".into(),
        "ServerAliveInterval=20".into(),
        "-o".into(),
        "ServerAliveCountMax=6".into(),
        "-o".into(),
        "NumberOfPasswordPrompts=1".into(),
        "-o".into(),
        "ForwardAgent=no".into(),
        "-o".into(),
        "IdentitiesOnly=yes".into(),
        "-o".into(),
        "PreferredAuthentications=publickey,password,keyboard-interactive".into(),
        "-o".into(),
        "StrictHostKeyChecking=ask".into(),
        "-o".into(),
        format!("UserKnownHostsFile={}", known_hosts.display()),
    ];
    match profile.auth {
        VpsAuth::Key => {
            args.push("-o".into());
            args.push("BatchMode=no".into());
            args.push("-i".into());
            args.push(profile.key_path.clone());
        }
        VpsAuth::Agent => {
            // No key file and no password: ssh uses the agent (and refuses
            // interactive password fallback).
            args.push("-o".into());
            args.push("PasswordAuthentication=no".into());
            args.push("-o".into());
            args.push("KbdInteractiveAuthentication=no".into());
        }
        VpsAuth::Password => {}
    }
    args.push("-p".into());
    args.push(profile.port.to_string());
    args.push(format!("{}@{}", profile.user, profile.host));
    args
}

// ---------------------------------------------------------------------------
// Connect / disconnect
// ---------------------------------------------------------------------------

/// Data dir for askpass prompt/answer files, per profile + generation.
/// Removes the askpass state folder of a throwaway profile (used after a
/// "Tes koneksi" SSH attempt).
pub fn cleanup_askpass(app: &AppHandle, profile_id: &str) {
    if let Ok(data_dir) = app.path().app_data_dir() {
        let _ = fs::remove_dir_all(data_dir.join("vps-askpass").join(profile_id));
    }
}

fn askpass_dir(data_dir: &Path, profile_id: &str, generation: u64) -> PathBuf {
    let dir = data_dir
        .join("vps-askpass")
        .join(profile_id)
        .join(generation.to_string());
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Starts the tunnel for `profile` (raw attempt; no automatic retry setup).
/// Callers use `connect_manual` / `connect_auto` below. Returns the new status
/// (online on success, error with a message otherwise). Never panics; a failed
/// start cleans up.
pub async fn connect(app: &AppHandle, profile: &VpsProfile, secret: Option<String>) -> TunnelStatus {
    let runner = app.state::<Tunnel>().0.get_or_create(&profile.id);
    // Cancel any previous tunnel of this profile and stale watcher first
    // (`stop_backend` bumps the generation, so capture the fresh value after).
    stop_backend(app, &runner).await;
    let generation = runner.generation.load(Ordering::SeqCst);
    {
        // Drop any pending host-key question from the previous attempt.
        let pending = runner.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
        if let Some(p) = pending {
            let _ = write_hostkey_answer(&p.askpass_dir, false);
        }
    }

    let base = TunnelStatus {
        state: State::Connecting,
        profile_id: Some(profile.id.clone()),
        host: Some(profile.host.clone()),
        port: None,
        error: None,
    };
    runner.set_status(app, base);
    if runner.generation.load(Ordering::SeqCst) != generation {
        // A disconnect raced with the start: never continue on a stale attempt.
        return runner.status();
    }

    let local_port = match resolve_local_port(profile) {
        Ok(port) => port,
        Err(err) => {
            return fail(app, &runner, generation, &profile.id, &profile.host, err);
        }
    };

    let status = match profile.mode {
        VpsMode::Ssh => connect_ssh(app, &runner, profile, secret, local_port, generation).await,
        VpsMode::Vless | VpsMode::Vmess => {
            connect_xray(app, &runner, profile, secret, local_port, generation).await
        }
        VpsMode::Socks | VpsMode::Http => {
            connect_relay(app, &runner, profile, secret, local_port, generation).await
        }
    };
    if status.state == State::Online {
        // Healthy again: reset the backoff series.
        runner.failures.store(0, Ordering::SeqCst);
        *runner.next_attempt.lock().expect("tunnel retry poisoned") = None;
    } else if runner.generation.load(Ordering::SeqCst) != generation {
        // Superseded by a disconnect/newer connect: report the current status
        // instead of this stale attempt's error.
        return runner.status();
    }
    status
}

/// User-initiated connect (`vps_connect` button / Save & Connect / banner):
/// marks the tunnel desired and starts a fresh retry series.
pub async fn connect_manual(app: &AppHandle, profile: &VpsProfile, secret: Option<String>) -> TunnelStatus {
    let runner = app.state::<Tunnel>().0.get_or_create(&profile.id);
    runner.note_connect_intent(profile_auto_connect(app));
    let status = {
        let _guard = runner.connect_lock.lock().await;
        // The bound accounts' hidden monitor views share their profile
        // folders: stop and wait for them before the tunnel (re)connects.
        crate::monitor::Monitor::stop_monitors_for_vps(app, &profile.id).await;
        connect(app, profile, secret).await
    };
    if status.state != State::Online {
        // A successful connect reopens the bound accounts (and their monitor
        // views) through `route::sync_route`; a failed one brings the monitors
        // back on the current fallback route.
        if let Some(monitor) = app.try_state::<crate::monitor::Monitor>() {
            monitor.inner().start(app);
        }
    }
    if status.state == State::Error {
        // Test drafts are throwaway profiles; their errors are reported in the
        // form, not logged as real VPS failures.
        if !profile.id.starts_with("__test__") {
            eprintln!(
                "[musecore] koneksi VPS {} ({}) gagal: {}",
                profile.id,
                profile.host,
                status.error.as_deref().unwrap_or("koneksi gagal")
            );
        }
        // A failure of the current attempt schedules the next backoff step
        // (a user disconnect in the meantime cancels it via `reset_retry`).
        if runner.status().state == State::Error && runner.desired.load(Ordering::SeqCst) {
            runner.schedule_retry();
        }
    }
    status
}

/// Automatic connect (startup / retry / health check) for one profile: only
/// runs when the user has not disconnected meanwhile.
pub async fn connect_auto(app: &AppHandle, profile_id: &str) -> TunnelStatus {
    let Some((profile, secret, auto)) = profile_target(app, profile_id) else {
        return app
            .try_state::<Tunnel>()
            .map(|t| t.0.status_of(profile_id))
            .unwrap_or_else(|| TunnelStatus::off(profile_id));
    };
    let runner = app.state::<Tunnel>().0.get_or_create(profile_id);
    {
        let _guard = runner.connect_lock.lock().await;
        // Re-check under the lock: a manual connect that held the lock may
        // have brought the tunnel online while this task was waiting.
        if !runner.desired.load(Ordering::SeqCst) || runner.status().state == State::Online {
            return runner.status();
        }
        // Stop the bound accounts' hidden monitor views first: they share the
        // account profile folder, so the route change after going online must
        // never race them for it.
        crate::monitor::Monitor::stop_monitors_for_vps(app, profile_id).await;
        let status = connect(app, &profile, secret).await;
        if status.state == State::Error && runner.status().state == State::Error {
            eprintln!(
                "[musecore] sambung otomatis VPS {} ({}) gagal: {}",
                profile.id,
                profile.host,
                status.error.as_deref().unwrap_or("koneksi gagal")
            );
            if runner.desired.load(Ordering::SeqCst) {
                runner.auto_retry.store(auto, Ordering::SeqCst);
                runner.schedule_retry();
            }
            // Reconnect failed: bring the hidden monitors back on the current
            // (fallback) route; a successful connect reopens them via sync_route.
            if let Some(monitor) = app.try_state::<crate::monitor::Monitor>() {
                monitor.inner().start(app);
            }
        }
        status
    }
}



/// Supervisor tick for one profile runner (sleep/resume, health check, retry).
async fn tick_runner(app: &AppHandle, profile_id: &str, runner: &Arc<Runner>, woke: bool) {
    let state_now = runner.status().state;
    if woke && runner.desired.load(Ordering::SeqCst) {
        if matches!(state_now, State::Online | State::Connecting) {
            // The PC slept: the ssh session/relay port is stale. Drop it and
            // reconnect right away rather than waiting for the backoff.
            eprintln!("[musecore] bangun dari tidur; memeriksa ulang tunnel VPS {profile_id}");
            let should_reconnect = {
                let _guard = runner.connect_lock.lock().await;
                if runner.desired.load(Ordering::SeqCst) {
                    stop_backend(app, runner).await;
                    // Drop the route/status now so the reconnect below
                    // rebuilds the views on the fresh tunnel instead of the
                    // dead port.
                    runner.set_status(app, TunnelStatus::off(profile_id));
                    true
                } else {
                    false
                }
            };
            if should_reconnect && profile_target(app, profile_id).is_some() {
                let _ = connect_auto(app, profile_id).await;
            }
        } else {
            // The tunnel was already in error before sleep: bring the
            // scheduled retry forward (if the profile wants retries).
            runner.retry_now();
        }
    } else if state_now == State::Online {
        if let Some(port) = runner.status().port {
            if !port_listening(port) {
                let _guard = runner.connect_lock.lock().await;
                let status = runner.status();
                if status.state == State::Online && status.port == Some(port) {
                    eprintln!("[musecore] port tunnel VPS {port} tidak menjawab; menyambung ulang");
                    stop_backend(app, runner).await;
                    // Drop the route now (accounts fall back); the retry
                    // brings it back online.
                    runner.set_status(app, TunnelStatus::off(profile_id));
                    runner.schedule_retry();
                }
            }
        }
    }

    if runner.status().state != State::Online
        && runner.retry_due()
        && profile_target(app, profile_id).is_some()
    {
        let _ = connect_auto(app, profile_id).await;
    }
}

/// One supervisor tick (called every second by `spawn_supervisor`): detects a
/// sleep/resume gap, checks every online tunnel's local port, and runs due
/// reconnect attempts under each runner's connect lock.
pub async fn supervisor_tick(app: &AppHandle, last_wall: &mut SystemTime) {
    let now = SystemTime::now();
    let woke = wake_gap_exceeded(now, *last_wall, WAKE_GAP.as_millis() as u64);
    *last_wall = now;

    let Some(tunnel) = app.try_state::<Tunnel>() else {
        return;
    };
    let tunnels = tunnel.0.clone();
    // Clone the list so no lock is held across an await.
    let runners: Vec<(String, Arc<Runner>)> = tunnels.all();
    for (profile_id, runner) in runners {
        tick_runner(app, &profile_id, &runner, woke).await;
    }
}

/// Background supervisor loop (started once at app setup, lives for the whole
/// process incl. while hidden in the tray): drives `supervisor_tick` every
/// second.
pub fn spawn_supervisor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_wall = SystemTime::now();
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            supervisor_tick(&app, &mut last_wall).await;
        }
    });
}

fn error_status(profile_id: &str, host: &str, error: String) -> TunnelStatus {
    TunnelStatus {
        state: State::Error,
        profile_id: Some(profile_id.to_string()),
        host: Some(host.to_string()),
        port: None,
        error: Some(error),
    }
}

/// Records a failed attempt only while its generation is still current; a
/// stale connect superseded by disconnect/a newer attempt leaves the status
/// alone.
fn fail(
    app: &AppHandle,
    runner: &Arc<Runner>,
    generation: u64,
    profile_id: &str,
    host: &str,
    error: String,
) -> TunnelStatus {
    if runner.generation.load(Ordering::SeqCst) != generation {
        return runner.status();
    }
    let status = error_status(profile_id, host, error);
    runner.set_status(app, status.clone());
    status
}

async fn connect_relay(
    app: &AppHandle,
    runner: &Arc<Runner>,
    profile: &VpsProfile,
    secret: Option<String>,
    local_port: u16,
    generation: u64,
) -> TunnelStatus {
    let Some(upstream) = upstream_of(profile, secret.as_deref()) else {
        return fail(app, runner, generation, &profile.id, &profile.host, "mode proxy tidak dikenal".into());
    };
    let (tx, rx) = watch::channel(false);
    // `relay::start_on` binds the exact port when fixed, or a random one for 0;
    // a fixed port was already checked free above.
    match relay::start_on_labeled(upstream.clone(), rx, local_port, &format!("vps:{}", profile.name)).await {
        Ok(port) => {
            if runner.generation.load(Ordering::SeqCst) != generation {
                // Superseded while binding (disconnect/newer connect).
                let _ = tx.send(true);
                return runner.status();
            }
            *runner.backend.lock().expect("tunnel backend poisoned") =
                Some(Backend::Relay { shutdown: tx, _upstream: upstream });
            let status = TunnelStatus {
                state: State::Online,
                profile_id: Some(profile.id.clone()),
                host: Some(profile.host.clone()),
                port: Some(port),
                error: None,
            };
            runner.had_online.store(true, Ordering::SeqCst);
            runner.set_status(app, status.clone());
            spawn_country_detect(app, &profile.id, port);
            status
        }
        Err(err) => {
            fail(app, runner, generation, &profile.id, &profile.host, format!("relay gagal: {err}"))
        }
    }
}

async fn connect_ssh(
    app: &AppHandle,
    runner: &Arc<Runner>,
    profile: &VpsProfile,
    secret: Option<String>,
    local_port: u16,
    generation: u64,
) -> TunnelStatus {
    let exe = ssh_exe();
    if !ssh_available(&exe) {
        return fail(app, runner, generation, &profile.id, &profile.host, format!("ssh.exe tidak ditemukan: {}", exe.display()));
    }
    if profile.auth == VpsAuth::Key && !Path::new(&profile.key_path).is_file() {
        return fail(app, runner, generation, &profile.id, &profile.host, "file private key tidak ditemukan".into());
    }
    if profile.auth == VpsAuth::Password && secret.as_deref().unwrap_or("").is_empty() {
        return fail(app, runner, generation, &profile.id, &profile.host, "password VPS belum diisi".into());
    }

    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string());
    let data_dir = match data_dir {
        Ok(dir) => dir,
        Err(err) => {
            return fail(app, runner, generation, &profile.id, &profile.host, format!("folder data tidak tersedia: {err}"));
        }
    };
    let _ = fs::create_dir_all(&data_dir);
    let known_hosts = data_dir.join("known_hosts");
    let askpass = askpass_dir(&data_dir, &profile.id, generation);
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("musecore.exe"));
    let args = ssh_args(profile, local_port, &known_hosts);

    let mut command = Command::new(&exe);
    command
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        // Askpass helper: our own binary in `--ssh-askpass` mode.
        .env("SSH_ASKPASS", &current_exe)
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("DISPLAY", "musecore:0")
        .env("MUSECORE_ASKPASS_DIR", &askpass)
        .env("MUSECORE_SSH_SECRET", secret.as_deref().unwrap_or(""));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for ssh.exe / askpass helper.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return fail(app, runner, generation, &profile.id, &profile.host, format!("gagal menjalankan ssh: {err}"));
        }
    };

    // Watch for a host-key prompt coming from the askpass helper: it writes
    // `prompt.txt` and blocks until we write `answer.txt`.
    let pending_dir = askpass.clone();
    let profile_id = profile.id.clone();
    let host = profile.host.clone();
    let app_for_prompt = app.clone();
    let runner_for_prompt = runner.clone();
    let stop_prompt = Arc::new(AtomicBool::new(false));
    let stop_prompt_thread = stop_prompt.clone();
    let prompt_watcher = std::thread::spawn(move || {
        let started = Instant::now();
        let deadline = Duration::from_secs(25);
        loop {
            if stop_prompt_thread.load(Ordering::SeqCst)
                || runner_for_prompt.generation.load(Ordering::SeqCst) != generation
            {
                return;
            }
            let prompt_file = pending_dir.join(PROMPT_TEXT_FILE);
            if let Ok(text) = fs::read_to_string(&prompt_file) {
                let _ = fs::remove_file(&prompt_file);
                let text = text.trim().to_string();
                if !text.is_empty() {
                    let prompt = HostkeyPrompt {
                        profile_id: profile_id.clone(),
                        host: host.clone(),
                        prompt: text,
                    };
                    {
                        let mut pending = runner_for_prompt.pending_hostkey.lock().expect("tunnel prompt poisoned");
                        *pending = Some(PendingHostkey {
                            askpass_dir: pending_dir.clone(),
                            prompt: prompt.clone(),
                        });
                    }
                    let _ = app_for_prompt.emit("vps:hostkey-prompt", prompt);
                }
            }
            if started.elapsed() >= deadline {
                return;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    });

    // Wait until the local SOCKS port answers (online), the child exits
    // (error), or the timeout fires.
    let deadline = Instant::now() + READY_TIMEOUT;
    let mut online = false;
    let mut exit_status: Option<String> = None;
    while Instant::now() < deadline {
        if runner.generation.load(Ordering::SeqCst) != generation {
            // Superseded by a newer connect/disconnect: stop this child.
            stop_prompt.store(true, Ordering::SeqCst);
            let _ = child.kill();
            let _ = child.wait();
            let _ = prompt_watcher.join();
            return runner.status();
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let stderr = read_child_stderr(&mut child);
                exit_status = Some(if stderr.is_empty() {
                    format!("ssh berhenti ({status})")
                } else {
                    stderr
                });
                break;
            }
            Ok(None) => {}
            Err(err) => {
                exit_status = Some(format!("ssh: {err}"));
                break;
            }
        }
        if tokio::net::TcpStream::connect(("127.0.0.1", local_port)).await.is_ok() {
            online = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    if !online {
        stop_prompt.store(true, Ordering::SeqCst);
        let _ = child.kill();
        let _ = child.wait();
        let _ = prompt_watcher.join();
        {
            let pending = runner.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
            if let Some(p) = pending {
                let _ = write_hostkey_answer(&p.askpass_dir, false);
            }
        }
        if runner.generation.load(Ordering::SeqCst) != generation {
            return runner.status();
        }
        let message = exit_status.unwrap_or_else(|| format!("tunnel SSH tidak siap dalam {} detik", READY_TIMEOUT.as_secs()));
        return fail(app, runner, generation, &profile.id, &profile.host, message);
    }

    // A disconnect/newer connect may have raced with the last poll; never
    // install a backend for a superseded generation.
    if runner.generation.load(Ordering::SeqCst) != generation {
        stop_prompt.store(true, Ordering::SeqCst);
        let _ = child.kill();
        let _ = child.wait();
        let _ = prompt_watcher.join();
        return runner.status();
    }

    *runner.backend.lock().expect("tunnel backend poisoned") = Some(Backend::Ssh { child });
    let status = TunnelStatus {
        state: State::Online,
        profile_id: Some(profile.id.clone()),
        host: Some(profile.host.clone()),
        port: Some(local_port),
        error: None,
    };
    runner.had_online.store(true, Ordering::SeqCst);
    runner.set_status(app, status.clone());
    spawn_country_detect(app, &profile.id, local_port);
    // Host-key questions only happen during the handshake; stop watching now.
    stop_prompt.store(true, Ordering::SeqCst);

    // Watch the ssh process for an unexpected exit. The thread only acts when
    // its generation is still current (not superseded by disconnect/connect).
    let app_watch = app.clone();
    let runner_watch = runner.clone();
    let profile_id_watch = profile.id.clone();
    let host_watch = profile.host.clone();
    std::thread::spawn(move || {
        let _ = prompt_watcher.join();
        loop {
            if runner_watch.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            let exited = {
                let mut guard = runner_watch.backend.lock().expect("tunnel backend poisoned");
                match guard.as_mut() {
                    Some(Backend::Ssh { child }) => match child.try_wait() {
                        Ok(Some(status)) => Some((status.to_string(), guard.take())),
                        Ok(None) => None,
                        Err(err) => Some((format!("ssh: {err}"), guard.take())),
                    },
                    _ => None,
                }
            };
            if let Some((exit, taken)) = exited {
                // Drop the taken backend (child already exited); clear pending
                // prompt if any.
                drop(taken);
                {
                    let pending = runner_watch.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
                    if let Some(p) = pending {
                        let _ = write_hostkey_answer(&p.askpass_dir, false);
                    }
                }
                if runner_watch.generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                let message = if exit.trim().is_empty() || exit.contains("exit status") {
                    format!("tunnel SSH terputus ({exit})")
                } else {
                    format!("tunnel SSH terputus: {exit}")
                };
                eprintln!(
                    "[musecore] tunnel VPS {profile_id_watch} terputus: {message}"
                );
                let status = error_status(&profile_id_watch, &host_watch, message);
                runner_watch.set_status(&app_watch, status);
                // Unexpected drop (network change, server side): schedule a
                // reconnect; a user disconnect already turned `desired` off
                // and bumped the generation so this watcher never gets here.
                runner_watch.schedule_retry();
                return;
            }
            if runner_watch.status().state == State::Off {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });

    status
}

fn read_child_stderr(child: &mut Child) -> String {
    let Some(mut pipe) = child.stderr.take() else {
        return String::new();
    };
    let mut raw = Vec::new();
    let _ = pipe.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    // Keep the last meaningful lines (ssh prints banners first); the UI shows
    // a short reason.
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("Warning: Permanently added"))
        .collect();
    lines
        .iter()
        .rev()
        .take(3)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join(" | ")
        .chars()
        .take(300)
        .collect()
}

fn read_xray_output(child: &mut Child) -> String {
    // Banner versi Xray memenuhi batas 300 karakter sehingga penyebab error
    // terpotong; baca stderr + stdout utuh lalu ringkas penyebabnya saja.
    let mut text = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let mut raw = Vec::new();
        let _ = pipe.read_to_end(&mut raw);
        text.push_str(&String::from_utf8_lossy(&raw));
        text.push('\n');
    }
    if let Some(mut out) = child.stdout.take() {
        let mut raw = Vec::new();
        let _ = out.read_to_end(&mut raw);
        text.push_str(&String::from_utf8_lossy(&raw));
    }
    crate::xray::summarize_error(&text)
}

async fn connect_xray(
    app: &AppHandle,
    runner: &Arc<Runner>,
    profile: &VpsProfile,
    secret: Option<String>,
    local_port: u16,
    generation: u64,
) -> TunnelStatus {
    let Some(exe) = crate::xray::find_xray_exe(Some(app)) else {
        return fail(
            app,
            runner,
            generation,
            &profile.id,
            &profile.host,
            "xray.exe tidak ditemukan di paket aplikasi".into(),
        );
    };
    let raw_link = secret.as_deref().unwrap_or("").trim();
    if raw_link.is_empty() {
        return fail(
            app,
            runner,
            generation,
            &profile.id,
            &profile.host,
            format!("tautan {} belum diisi", profile.mode.label()),
        );
    }
    let parsed = match crate::xray::parse_link(profile.mode, raw_link) {
        Ok(p) => p,
        Err(err) => return fail(app, runner, generation, &profile.id, &profile.host, err),
    };
    let config_bytes = match serde_json::to_vec(&parsed.build_config(local_port)) {
        Ok(b) => b,
        Err(err) => {
            return fail(
                app,
                runner,
                generation,
                &profile.id,
                &profile.host,
                format!("konfigurasi Xray gagal disusun: {err}"),
            );
        }
    };

    let mut command = Command::new(&exe);
    command
        .args(["-format", "json", "-config", "stdin:"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return fail(
                app,
                runner,
                generation,
                &profile.id,
                &profile.host,
                format!("gagal menjalankan xray.exe: {err}"),
            );
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        if let Err(err) = stdin.write_all(&config_bytes) {
            let _ = child.kill();
            let _ = child.wait();
            return fail(
                app,
                runner,
                generation,
                &profile.id,
                &profile.host,
                format!("gagal mengirim konfigurasi ke xray.exe: {err}"),
            );
        }
    }

    let deadline = Instant::now() + READY_TIMEOUT;
    let mut online = false;
    let mut exit_reason: Option<String> = None;
    while Instant::now() < deadline {
        if runner.generation.load(Ordering::SeqCst) != generation {
            let _ = child.kill();
            let _ = child.wait();
            return runner.status();
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let detail = read_xray_output(&mut child);
                exit_reason = Some(if detail.is_empty() {
                    format!("core Xray berhenti ({status})")
                } else {
                    detail
                });
                break;
            }
            Ok(None) => {}
            Err(err) => {
                exit_reason = Some(format!("xray: {err}"));
                break;
            }
        }
        if tokio::net::TcpStream::connect(("127.0.0.1", local_port)).await.is_ok() {
            online = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    if !online {
        let _ = child.kill();
        let _ = child.wait();
        if runner.generation.load(Ordering::SeqCst) != generation {
            return runner.status();
        }
        let message = exit_reason
            .unwrap_or_else(|| "core Xray tidak membuka port SOCKS lokal".into());
        return fail(app, runner, generation, &profile.id, &profile.host, message);
    }

    if runner.generation.load(Ordering::SeqCst) != generation {
        let _ = child.kill();
        let _ = child.wait();
        return runner.status();
    }

    // Drain unused pipes once online so nothing can block even on unexpected warnings.
    let _ = child.stdout.take();
    let _ = child.stderr.take();

    *runner.backend.lock().expect("tunnel backend poisoned") = Some(Backend::Xray { child });
    let status = TunnelStatus {
        state: State::Online,
        profile_id: Some(profile.id.clone()),
        host: Some(profile.host.clone()),
        port: Some(local_port),
        error: None,
    };
    runner.had_online.store(true, Ordering::SeqCst);
    runner.set_status(app, status.clone());
    spawn_country_detect(app, &profile.id, local_port);

    let app_watch = app.clone();
    let runner_watch = runner.clone();
    let profile_id_watch = profile.id.clone();
    let host_watch = profile.host.clone();
    let mode_label = profile.mode.label();
    std::thread::spawn(move || loop {
        if runner_watch.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let exited = {
            let mut guard = runner_watch.backend.lock().expect("tunnel backend poisoned");
            match guard.as_mut() {
                Some(Backend::Xray { child }) => match child.try_wait() {
                    Ok(Some(st)) => Some((st.to_string(), guard.take())),
                    Ok(None) => None,
                    Err(err) => Some((format!("xray: {err}"), guard.take())),
                },
                _ => None,
            }
        };
        if let Some((exit, taken)) = exited {
            drop(taken);
            if runner_watch.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            let message = format!("tunnel {mode_label} terputus ({exit})");
            eprintln!("[musecore] tunnel VPS {profile_id_watch} terputus: {message}");
            let status = error_status(&profile_id_watch, &host_watch, message);
            runner_watch.set_status(&app_watch, status);
            runner_watch.schedule_retry();
            return;
        }
        if runner_watch.status().state == State::Off {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    });

    status
}

/// Stops whatever backend is running (child killed, relay shut down), without
/// touching the status. Bumps the generation so watchers stop.
async fn stop_backend(app: &AppHandle, runner: &Arc<Runner>) {
    let _ = app;
    runner.generation.fetch_add(1, Ordering::SeqCst);
    // Answer any pending host-key question with "no" so a blocked askpass
    // helper exits instead of lingering.
    {
        let pending = runner.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
        if let Some(p) = pending {
            let _ = write_hostkey_answer(&p.askpass_dir, false);
        }
    }
    let backend = runner.backend.lock().expect("tunnel backend poisoned").take();
    if let Some(backend) = backend {
        match backend {
            Backend::Ssh { mut child } | Backend::Xray { mut child } => {
                let _ = child.kill();
                let _ = child.wait();
            }
            Backend::Relay { shutdown, .. } => {
                let _ = shutdown.send(true);
            }
        }
    }
}

/// Stops one profile's tunnel and sets its status to `off` (Electron/Gemuse
/// "Putuskan tunnel"). Also cancels any scheduled auto-reconnect: only an
/// explicit connect starts it again.
pub async fn disconnect_profile(app: &AppHandle, profile_id: &str) {
    let Some(runner) = app.try_state::<Tunnel>().and_then(|t| t.0.get(profile_id)) else {
        return;
    };
    runner.reset_retry();
    stop_backend(app, &runner).await;
    runner.set_status(app, TunnelStatus::off(profile_id));
}

/// Stops every running tunnel (legacy global disconnect / settings action).
pub async fn disconnect(app: &AppHandle) {
    let Some(tunnel) = app.try_state::<Tunnel>() else {
        return;
    };
    let runners = tunnel.0.all();
    for (profile_id, runner) in runners {
        runner.reset_retry();
        stop_backend(app, &runner).await;
        runner.set_status(app, TunnelStatus::off(&profile_id));
    }
}

/// Kills every running tunnel synchronously (used on quit so no `ssh.exe` is
/// left behind).
pub fn shutdown_sync(app: &AppHandle) {
    let Some(state) = app.try_state::<Tunnel>() else { return };
    for (profile_id, runner) in state.0.all() {
        runner.reset_retry();
        stop_backend_sync(&runner);
        *runner.status.lock().expect("tunnel status poisoned") = TunnelStatus::off(&profile_id);
    }
}

/// Synchronous backend stop shared by `shutdown_sync` (no async runtime when
/// the process is exiting).
fn stop_backend_sync(runner: &Arc<Runner>) {
    runner.generation.fetch_add(1, Ordering::SeqCst);
    {
        let pending = runner.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
        if let Some(p) = pending {
            let _ = write_hostkey_answer(&p.askpass_dir, false);
        }
    }
    let backend = runner.backend.lock().expect("tunnel backend poisoned").take();
    if let Some(backend) = backend {
        match backend {
            Backend::Ssh { mut child } | Backend::Xray { mut child } => {
                let _ = child.kill();
                let _ = child.wait();
            }
            Backend::Relay { shutdown, .. } => {
                let _ = shutdown.send(true);
            }
        }
    }
}

/// Answers a pending SSH host-key prompt (`accept` = Masuk / Percaya).
/// When profile_id is omitted the first pending prompt is answered.
pub fn answer_hostkey(app: &AppHandle, profile_id: Option<&str>, accept: bool) -> Result<(), String> {
    let tunnel = app.try_state::<Tunnel>().ok_or("tunnel belum siap")?;
    let runners: Vec<Arc<Runner>> = match profile_id.filter(|id| !id.is_empty()) {
        Some(id) => tunnel.0.get(id).into_iter().collect(),
        None => tunnel.0.all().into_iter().map(|(_, r)| r).collect(),
    };
    let mut found: Option<(Arc<Runner>, PendingHostkey)> = None;
    for runner in runners {
        let pending = runner.pending_hostkey.lock().expect("tunnel prompt poisoned").take();
        if let Some(pending) = pending {
            found = Some((runner, pending));
            break;
        }
    }
    let Some((runner, pending)) = found else {
        return Err("tidak ada konfirmasi fingerprint yang tertunda".into());
    };
    write_hostkey_answer(&pending.askpass_dir, accept).map_err(|e| e.to_string())?;
    if !accept {
        // Rejecting the fingerprint stops that profile's tunnel.
        let app = app.clone();
        let id = pending.prompt.profile_id.clone();
        tauri::async_runtime::spawn(async move {
            disconnect_profile(&app, &id).await;
        });
    }
    let _ = runner;
    let _ = app.emit("vps:hostkey-prompt", Option::<HostkeyPrompt>::None);
    Ok(())
}

/// Pending host-key prompts (one per connecting SSH profile).
pub fn pending_prompts(app: &AppHandle) -> Vec<HostkeyPrompt> {
    let Some(tunnel) = app.try_state::<Tunnel>() else {
        return Vec::new();
    };
    tunnel
        .0
        .all()
        .into_iter()
        .filter_map(|(_, r)| r.pending_prompt())
        .collect()
}

// ---------------------------------------------------------------------------
// Exit IP test
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitIpResult {
    pub ok: bool,
    pub ip: Option<String>,
    pub country: Option<String>,
    pub error: Option<String>,
}

/// Once the tunnel is online, reads the exit country and fills the profile's
/// country when it is unknown or auto-detected (a manual country wins). That
/// country is the default "world time" timezone of the profile's accounts.
pub fn spawn_country_detect(app: &AppHandle, profile_id: &str, port: u16) {
    let app = app.clone();
    let profile_id = profile_id.to_string();
    tauri::async_runtime::spawn(async move {
        let result = test_exit_ip(port).await;
        let Some(country) = result.country.filter(|c| !c.is_empty()) else {
            return;
        };
        let updated = {
            let Some(state) = app.try_state::<crate::Vps>() else {
                return;
            };
            let mut store = state.0.lock().expect("vps store poisoned");
            store.set_detected_country(&profile_id, &country)
        };
        if let Ok(Some(view)) = updated {
            let _ = app.emit("vps:state-changed", &view);
            crate::timezone::apply_accounts_for_vps(&app, &profile_id);
        }
    });
}

/// Reads the exit IP + country through the local SOCKS port (ipwho.is, plain
/// HTTP like the pool probe - no TLS stack in the core).
pub async fn test_exit_ip(port: u16) -> ExitIpResult {
    let upstream = Upstream {
        kind: Kind::Socks5,
        host: "127.0.0.1".into(),
        port,
        username: None,
        password: None,
    };
    let info = crate::proxies::exit_info_through(&upstream, true).await;
    match info {
        Some(info) => ExitIpResult { ok: true, ip: Some(info.ip), country: info.country, error: None },
        None => ExitIpResult {
            ok: false,
            ip: None,
            country: None,
            error: Some("tidak bisa membaca IP keluar lewat tunnel".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> VpsProfile {
        VpsProfile {
            id: "p1".into(),
            name: "VPS".into(),
            mode: VpsMode::Ssh,
            host: "203.0.113.10".into(),
            port: 2222,
            user: "root".into(),
            auth: VpsAuth::Password,
            key_path: String::new(),
            local_port: 0,
            secret_enc: None,
            ..VpsProfile::default()
        }
    }

    #[test]
    fn ssh_args_match_gemuse_hardening() {
        let p = profile();
        let args = ssh_args(&p, 10801, Path::new(r"C:\data\known_hosts"));
        let joined = args.join(" ");
        assert!(joined.contains("-F none -N -T -D 127.0.0.1:10801"));
        assert!(joined.contains("ExitOnForwardFailure=yes"));
        assert!(joined.contains("ConnectTimeout=15"));
        assert!(joined.contains("TCPKeepAlive=yes"));
        assert!(joined.contains("ServerAliveInterval=20"));
        assert!(joined.contains("ServerAliveCountMax=6"));
        assert!(joined.contains("NumberOfPasswordPrompts=1"));
        assert!(joined.contains("ForwardAgent=no"));
        assert!(joined.contains("IdentitiesOnly=yes"));
        assert!(joined.contains("StrictHostKeyChecking=ask"));
        assert!(joined.contains(r"UserKnownHostsFile=C:\data\known_hosts"));
        assert!(joined.ends_with("-p 2222 root@203.0.113.10"));
    }

    #[test]
    fn ssh_args_key_and_agent() {
        let mut key = profile();
        key.auth = VpsAuth::Key;
        key.key_path = r"C:\keys\id_ed25519".into();
        let joined = ssh_args(&key, 1080, Path::new("kh")).join(" ");
        assert!(joined.contains(r"-i C:\keys\id_ed25519"));
        assert!(!joined.contains("PasswordAuthentication=no"));

        let mut agent = profile();
        agent.auth = VpsAuth::Agent;
        let joined = ssh_args(&agent, 1080, Path::new("kh")).join(" ");
        assert!(joined.contains("PasswordAuthentication=no"));
        assert!(joined.contains("KbdInteractiveAuthentication=no"));
        assert!(!joined.contains("-i "));
    }

    #[test]
    fn upstream_follows_mode() {
        let p = profile();
        assert!(upstream_of(&p, Some("rahasia")).is_none());
        let mut socks = p.clone();
        socks.mode = VpsMode::Socks;
        socks.user = "u".into();
        socks.port = 1080;
        let up = upstream_of(&socks, Some("pw")).unwrap();
        assert_eq!(up.kind, Kind::Socks5);
        assert_eq!(up.host, "203.0.113.10");
        assert_eq!(up.port, 1080);
        assert_eq!(up.username.as_deref(), Some("u"));
        assert_eq!(up.password.as_deref(), Some("pw"));
        let mut http = socks.clone();
        http.mode = VpsMode::Http;
        assert_eq!(upstream_of(&http, None).unwrap().kind, Kind::Http);
    }

    #[test]
    fn free_port_is_bindable() {
        let port = free_local_port().unwrap();
        assert!(port > 0);
        assert!(port_is_free(port));
    }

    #[test]
    fn hostkey_answer_file_is_written() {
        let dir = std::env::temp_dir().join(format!("musecore-askpass-{}", crate::accounts::new_id()));
        fs::create_dir_all(&dir).unwrap();
        write_hostkey_answer(&dir, true).unwrap();
        assert_eq!(fs::read_to_string(dir.join(ANSWER_FILE)).unwrap(), "yes");
        write_hostkey_answer(&dir, false).unwrap();
        assert_eq!(fs::read_to_string(dir.join(ANSWER_FILE)).unwrap(), "no");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backoff_series_matches_gemuse() {
        let secs = |n: u32| backoff_for(n).as_secs();
        assert_eq!(secs(0), 2);
        assert_eq!(secs(1), 5);
        assert_eq!(secs(2), 10);
        assert_eq!(secs(3), 20);
        assert_eq!(secs(4), 20);
        assert_eq!(secs(99), 20);
    }

    #[test]
    fn wake_gap_detection() {
        let now = SystemTime::now();
        let base = now - Duration::from_secs(10);
        assert!(!wake_gap_exceeded(now, base, 30_000));
        let slept = now - Duration::from_secs(120);
        assert!(wake_gap_exceeded(now, slept, 30_000));
        // Backwards jump (clock change) is treated as a wake.
        let future = now + Duration::from_secs(60);
        assert!(wake_gap_exceeded(now, future, 30_000));
    }

    #[test]
    fn disconnect_cancels_retry() {
        let runner = Runner::default();
        runner.note_connect_intent(true);
        runner.had_online.store(true, Ordering::SeqCst);
        runner.schedule_retry();
        assert!(runner.wants_retry());
        // Scheduled in the future: not due yet.
        assert!(!runner.retry_due());
        runner.retry_now();
        assert!(runner.retry_due());
        runner.reset_retry();
        assert!(!runner.wants_retry());
        assert!(!runner.retry_due());
        assert!(!runner.desired.load(Ordering::SeqCst));
        assert_eq!(runner.failures.load(Ordering::SeqCst), 0);
        assert!(runner.next_attempt.lock().unwrap().is_none());
    }

    #[test]
    fn manual_connect_beats_prior_failures() {
        let runner = Runner::default();
        runner.failures.store(3, Ordering::SeqCst);
        runner.note_connect_intent(false);
        assert!(runner.desired.load(Ordering::SeqCst));
        assert_eq!(runner.failures.load(Ordering::SeqCst), 0);
        assert!(!runner.wants_retry(), "no online yet and autoConnect off");
        runner.schedule_retry();
        assert!(!runner.retry_due(), "a plain manual failure does not auto-retry");
        runner.had_online.store(true, Ordering::SeqCst);
        assert!(runner.wants_retry());
    }

    #[test]
    fn status_helpers() {
        let off = TunnelStatus::default();
        assert!(!off.is_online());
        assert_eq!(off.socks_port(), None);
        let online = TunnelStatus {
            state: State::Online,
            profile_id: Some("p".into()),
            host: Some("h".into()),
            port: Some(1080),
            error: None,
        };
        assert!(online.is_online());
        assert_eq!(online.socks_port(), Some(1080));
    }
}
