//! Runner VPN WireGuard: wireproxy userspace terpin yang sama dengan
//! Android (commit e000749, dibangun dari sumber di CI untuk Windows,
//! dibundel sebagai `wireproxy.exe`), dibuka sebagai proxy SOCKS lokal
//! 127.0.0.1 untuk view akun yang memakai profil ini. Persis Android:
//! .conf Proton ditempel/dipilih, dinormalisasi (lihat `wireguard.rs`),
//! percobaan pertama apa adanya lalu varian IPv4 saja bila proses mati,
//! tanpa fallback diam-diam keluar VPN. Berkas runtime berisi .conf
//! hanya hidup selama tunnel jalan dan dihapus saat berhenti; kunci
//! tidak pernah tampil/dilog (log anak disaring dari pola kunci).
//!
//! Status didorong ke UI sebagai `vps:status-changed`.

use crate::proxy::{Kind, Upstream};
use crate::vps::VpsProfile;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

/// Android menunggu port proxy lokal 12 detik; handshake WireGuard
/// terjadi saat koneksi pertama lewat, port terbuka = config ok.
const READY_TIMEOUT: Duration = Duration::from_secs(12);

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

/// Proses wireproxy yang sedang jalan + berkas runtime-nya.
struct Backend {
    child: Child,
    runtime_file: PathBuf,
}

/// Backoff steps (seconds) between automatic reconnect attempts. The last
/// step repeats until the tunnel comes back online.
const BACKOFF_SECS: [u64; 4] = [2, 5, 10, 20];
/// A wall-clock gap between supervisor ticks larger than this means the PC
/// slept/resumed (the supervisor ticks once a second).
const WAKE_GAP: Duration = Duration::from_secs(30);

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

fn profile_auto_connect(app: &AppHandle) -> bool {
    app.try_state::<crate::Vps>()
        .map(|s| s.0.lock().expect("vps store poisoned").auto_connect())
        .unwrap_or(false)
}

/// Profile + decrypted .conf + the autoConnect flag.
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
    /// Bumped on every connect/disconnect so stale watchers/retries stop.
    generation: AtomicU64,
    had_online: AtomicBool,
    desired: AtomicBool,
    auto_retry: AtomicBool,
    failures: AtomicU32,
    next_attempt: Mutex<Option<Instant>>,
    connect_lock: tokio::sync::Mutex<()>,
}

impl Default for Runner {
    fn default() -> Self {
        Self {
            status: Mutex::new(TunnelStatus::default()),
            backend: Mutex::new(None),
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
        if let Some(id) = status.profile_id.as_deref() {
            crate::timezone::apply_accounts_for_vps(app, id);
        }
        // Online <-> offline flips reopen the accounts assigned to this profile.
        crate::route::sync_route(app, &status);
    }

    pub fn note_connect_intent(&self, auto_retry: bool) {
        self.desired.store(true, Ordering::SeqCst);
        self.auto_retry.store(auto_retry, Ordering::SeqCst);
        self.failures.store(0, Ordering::SeqCst);
        *self.next_attempt.lock().expect("tunnel retry poisoned") = None;
    }

    fn wants_retry(&self) -> bool {
        self.desired.load(Ordering::SeqCst)
            && (self.had_online.load(Ordering::SeqCst) || self.auto_retry.load(Ordering::SeqCst))
    }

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

/// Every tunnel runner, one per VPN profile (`profileId -> Runner`). Each
/// profile owns its own wireproxy child and local SOCKS port, so an
/// unlocked VPN can be shared by any number of accounts.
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

    /// Drops a throwaway runner (e.g. after a connection-test tunnel).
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
// Ports / wireproxy discovery
// ---------------------------------------------------------------------------

pub fn free_local_port() -> Option<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    listener.local_addr().ok().map(|a| a.port())
}

fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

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

/// wireproxy.exe dibundel sebagai resource Tauri di samping aplikasi.
/// `MUSEROOM_WIREPROXY` hanya untuk pengembangan/tes lokal.
fn wireproxy_exe(app: &AppHandle) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MUSEROOM_WIREPROXY").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join("wireproxy.exe"));
        candidates.push(dir.join("resources").join("wireproxy.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("wireproxy.exe"));
            candidates.push(dir.join("resources").join("wireproxy.exe"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Saring apa pun yang menyerupai kunci WireGuard dari log anak.
fn sanitize_log(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if (42..=44).contains(&run.len()) {
            out.push_str("***");
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in line.chars() {
        if c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=' {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

// ---------------------------------------------------------------------------
// Connect / disconnect
// ---------------------------------------------------------------------------

fn error_status(profile_id: &str, host: &str, error: String) -> TunnelStatus {
    TunnelStatus {
        state: State::Error,
        profile_id: Some(profile_id.to_string()),
        host: Some(host.to_string()),
        port: None,
        error: Some(error),
    }
}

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

/// Satu percobaan wireproxy. `Err(pesan aman)` bila proses mati/tidak siap.
fn start_once(
    app: &AppHandle,
    profile: &VpsProfile,
    conf: &str,
    endpoint: &str,
    ipv4_only: bool,
    local_port: u16,
    generation: u64,
) -> Result<Backend, String> {
    let exe = wireproxy_exe(app).ok_or_else(|| {
        "Komponen VPN (wireproxy.exe) tidak ada di paket aplikasi ini. Pasang ulang MuseRoom dari installer terbaru.".to_string()
    })?;
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let dir = data_dir.join("vpn-runtime");
    fs::create_dir_all(&dir).map_err(|e| format!("gagal membuat folder runtime VPN: {e}"))?;
    let safe_id: String = profile
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let runtime_file = dir.join(format!("wg-{safe_id}-{generation}.conf"));
    let runtime = crate::wireguard::runtime_conf(conf, ipv4_only, local_port);
    fs::write(&runtime_file, runtime)
        .map_err(|e| format!("gagal menulis berkas runtime VPN: {e}"))?;

    let mut command = Command::new(&exe);
    command
        .arg("-c")
        .arg(&runtime_file)
        .current_dir(&dir)
        .env("HOME", &dir)
        .env("TMPDIR", &dir)
        .env("GOTRACEBACK", "single")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: wireproxy tidak membuka jendela konsol.
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            let _ = fs::remove_file(&runtime_file);
            return Err(format!("gagal menjalankan wireproxy: {err}"));
        }
    };
    // Kumpulkan ekor log (tersaring) untuk pesan error yang berguna.
    let tail = Arc::new(Mutex::new(String::new()));
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
                   child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)]
    .into_iter()
    .flatten()
    {
        let tail = tail.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let safe = sanitize_log(&line);
                let mut guard = tail.lock().expect("log tail poisoned");
                guard.push_str(&safe);
                guard.push('\n');
                if guard.len() > 4000 {
                    let cut = guard.len() - 4000;
                    guard.drain(..cut);
                }
            }
        });
    }
    let tail_summary = |tail: &Arc<Mutex<String>>| -> String {
        let text = tail.lock().expect("log tail poisoned").clone();
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.is_empty() {
            "Tidak ada pesan dari tunnel.".to_string()
        } else {
            format!(
                "Pesan tunnel: {}",
                lines
                    .iter()
                    .rev()
                    .take(3)
                    .rev()
                    .map(|l| l.chars().take(120).collect::<String>())
                    .collect::<Vec<_>>()
                    .join(" | ")
            )
        }
    };

    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                std::thread::sleep(Duration::from_millis(300));
                let _ = fs::remove_file(&runtime_file);
                return Err(format!(
                    "Tunnel VPN berhenti saat mulai (endpoint {endpoint}, kode keluar {}{}). {}",
                    status.code().map(|c| c.to_string()).unwrap_or_else(|| "-".into()),
                    if ipv4_only { ", varian IPv4" } else { "" },
                    tail_summary(&tail)
                ));
            }
            Ok(None) => {}
            Err(err) => {
                let _ = child.kill();
                let _ = fs::remove_file(&runtime_file);
                return Err(format!("Tunnel VPN gagal diperiksa: {err}"));
            }
        }
        if port_listening(local_port) {
            return Ok(Backend { child, runtime_file });
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&runtime_file);
            return Err(format!(
                "Tunnel VPN tidak siap dalam {} detik (endpoint {endpoint}). {}",
                READY_TIMEOUT.as_secs(),
                tail_summary(&tail)
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

async fn connect_wireguard(
    app: &AppHandle,
    runner: &Arc<Runner>,
    profile: &VpsProfile,
    secret: Option<String>,
    local_port: u16,
    generation: u64,
) -> TunnelStatus {
    let Some(conf) = secret.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return fail(
            app, runner, generation, &profile.id, &profile.host,
            "Profil VPN ini belum punya file .conf. Edit profil lalu tempel atau pilih file .conf dari Proton VPN.".into(),
        );
    };
    let Some(info) = crate::wireguard::parse_conf(&conf) else {
        return fail(
            app, runner, generation, &profile.id, &profile.host,
            "Berkas VPN profil ini tidak terbaca sebagai konfigurasi WireGuard.".into(),
        );
    };
    // Persis Android: percobaan 1 apa adanya, percobaan 2 varian IPv4.
    // Keduanya tetap di dalam tunnel; tidak ada fallback keluar VPN.
    let mut last_error = String::new();
    for ipv4_only in [false, true] {
        if runner.generation.load(Ordering::SeqCst) != generation {
            return runner.status();
        }
        let app2 = app.clone();
        let profile2 = profile.clone();
        let conf2 = conf.clone();
        let endpoint = info.endpoint.clone();
        let attempt = tokio::task::spawn_blocking(move || {
            start_once(&app2, &profile2, &conf2, &endpoint, ipv4_only, local_port, generation)
        })
        .await;
        match attempt {
            Ok(Ok(backend)) => {
                if runner.generation.load(Ordering::SeqCst) != generation {
                    let mut backend = backend;
                    let _ = backend.child.kill();
                    let _ = backend.child.wait();
                    let _ = fs::remove_file(&backend.runtime_file);
                    return runner.status();
                }
                *runner.backend.lock().expect("tunnel backend poisoned") = Some(backend);
                let status = TunnelStatus {
                    state: State::Online,
                    profile_id: Some(profile.id.clone()),
                    host: Some(profile.host.clone()),
                    port: Some(local_port),
                    error: None,
                };
                runner.had_online.store(true, Ordering::SeqCst);
                runner.set_status(app, status.clone());
                spawn_watcher(app, runner, profile, generation);
                spawn_country_detect(app, &profile.id, local_port);
                return status;
            }
            Ok(Err(err)) => last_error = err,
            Err(err) => last_error = format!("Tunnel VPN gagal mulai: {err}"),
        }
    }
    fail(app, runner, generation, &profile.id, &profile.host, last_error)
}

/// Pantau proses wireproxy: mati tak terduga -> status error + jadwal
/// sambung ulang (supervisor), berkas runtime dihapus.
fn spawn_watcher(app: &AppHandle, runner: &Arc<Runner>, profile: &VpsProfile, generation: u64) {
    let app = app.clone();
    let runner = runner.clone();
    let profile_id = profile.id.clone();
    let host = profile.host.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        if runner.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let exited = {
            let mut guard = runner.backend.lock().expect("tunnel backend poisoned");
            match guard.as_mut() {
                Some(backend) => match backend.child.try_wait() {
                    Ok(Some(status)) => {
                        let backend = guard.take().expect("backend ada");
                        let _ = fs::remove_file(&backend.runtime_file);
                        Some(status)
                    }
                    _ => None,
                },
                None => return,
            }
        };
        if let Some(status) = exited {
            if runner.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            eprintln!(
                "[museroom] tunnel VPN {profile_id} terputus (kode keluar {})",
                status.code().map(|c| c.to_string()).unwrap_or_else(|| "-".into())
            );
            let error = error_status(
                &profile_id,
                &host,
                "Tunnel VPN terputus. MuseRoom menyambung ulang otomatis bila profil ini masih diinginkan.".into(),
            );
            runner.set_status(&app, error);
            if runner.desired.load(Ordering::SeqCst) {
                runner.schedule_retry();
            }
            return;
        }
    });
}

pub async fn connect(app: &AppHandle, profile: &VpsProfile, secret: Option<String>) -> TunnelStatus {
    let runner = app.state::<Tunnel>().0.get_or_create(&profile.id);
    stop_backend(app, &runner).await;
    let generation = runner.generation.load(Ordering::SeqCst);
    runner.set_status(
        app,
        TunnelStatus {
            state: State::Connecting,
            profile_id: Some(profile.id.clone()),
            host: Some(profile.host.clone()),
            port: None,
            error: None,
        },
    );
    if runner.generation.load(Ordering::SeqCst) != generation {
        return runner.status();
    }
    let local_port = match resolve_local_port(profile) {
        Ok(port) => port,
        Err(err) => return fail(app, &runner, generation, &profile.id, &profile.host, err),
    };
    let status = connect_wireguard(app, &runner, profile, secret, local_port, generation).await;
    if status.state == State::Online {
        runner.failures.store(0, Ordering::SeqCst);
        *runner.next_attempt.lock().expect("tunnel retry poisoned") = None;
    } else if runner.generation.load(Ordering::SeqCst) != generation {
        return runner.status();
    }
    status
}

/// User-initiated connect: marks the tunnel desired, fresh retry series.
pub async fn connect_manual(app: &AppHandle, profile: &VpsProfile, secret: Option<String>) -> TunnelStatus {
    let runner = app.state::<Tunnel>().0.get_or_create(&profile.id);
    runner.note_connect_intent(profile_auto_connect(app));
    let status = {
        let _guard = runner.connect_lock.lock().await;
        crate::monitor::Monitor::stop_monitors_for_vps(app, &profile.id).await;
        connect(app, profile, secret).await
    };
    if status.state != State::Online {
        if let Some(monitor) = app.try_state::<crate::monitor::Monitor>() {
            monitor.inner().start(app);
        }
    }
    if status.state == State::Error {
        if !profile.id.starts_with("__test__") {
            eprintln!(
                "[museroom] koneksi VPN {} ({}) gagal: {}",
                profile.id,
                profile.host,
                status.error.as_deref().unwrap_or("koneksi gagal")
            );
        }
        if runner.status().state == State::Error && runner.desired.load(Ordering::SeqCst) {
            runner.schedule_retry();
        }
    }
    status
}

/// Automatic connect (startup / retry / health check) for one profile.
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
        if !runner.desired.load(Ordering::SeqCst) || runner.status().state == State::Online {
            return runner.status();
        }
        crate::monitor::Monitor::stop_monitors_for_vps(app, profile_id).await;
        let status = connect(app, &profile, secret).await;
        if status.state == State::Error && runner.status().state == State::Error {
            eprintln!(
                "[museroom] sambung otomatis VPN {} ({}) gagal: {}",
                profile.id,
                profile.host,
                status.error.as_deref().unwrap_or("koneksi gagal")
            );
            if runner.desired.load(Ordering::SeqCst) {
                runner.auto_retry.store(auto, Ordering::SeqCst);
                runner.schedule_retry();
            }
            if let Some(monitor) = app.try_state::<crate::monitor::Monitor>() {
                monitor.inner().start(app);
            }
        }
        status
    }
}

async fn tick_runner(app: &AppHandle, profile_id: &str, runner: &Arc<Runner>, woke: bool) {
    let state_now = runner.status().state;
    if woke && runner.desired.load(Ordering::SeqCst) {
        if matches!(state_now, State::Online | State::Connecting) {
            eprintln!("[museroom] bangun dari tidur; memeriksa ulang tunnel VPN {profile_id}");
            let should_reconnect = {
                let _guard = runner.connect_lock.lock().await;
                if runner.desired.load(Ordering::SeqCst) {
                    stop_backend(app, runner).await;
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
            runner.retry_now();
        }
    } else if state_now == State::Online {
        if let Some(port) = runner.status().port {
            if !port_listening(port) {
                let _guard = runner.connect_lock.lock().await;
                let status = runner.status();
                if status.state == State::Online && status.port == Some(port) {
                    eprintln!("[museroom] port tunnel VPN {port} tidak menjawab; menyambung ulang");
                    stop_backend(app, runner).await;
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

pub async fn supervisor_tick(app: &AppHandle, last_wall: &mut SystemTime) {
    let now = SystemTime::now();
    let woke = wake_gap_exceeded(now, *last_wall, WAKE_GAP.as_millis() as u64);
    *last_wall = now;
    let Some(tunnel) = app.try_state::<Tunnel>() else {
        return;
    };
    let runners: Vec<(String, Arc<Runner>)> = tunnel.0.all();
    for (profile_id, runner) in runners {
        tick_runner(app, &profile_id, &runner, woke).await;
    }
}

pub fn spawn_supervisor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_wall = SystemTime::now();
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            supervisor_tick(&app, &mut last_wall).await;
        }
    });
}

async fn stop_backend(_app: &AppHandle, runner: &Arc<Runner>) {
    stop_backend_sync(runner);
}

/// Stops one profile's tunnel and sets its status to `off`. Also cancels
/// any scheduled auto-reconnect.
pub async fn disconnect_profile(app: &AppHandle, profile_id: &str) {
    let Some(runner) = app.try_state::<Tunnel>().and_then(|t| t.0.get(profile_id)) else {
        return;
    };
    runner.reset_retry();
    stop_backend(app, &runner).await;
    runner.set_status(app, TunnelStatus::off(profile_id));
}

/// Stops every running tunnel.
pub async fn disconnect(app: &AppHandle) {
    let Some(tunnel) = app.try_state::<Tunnel>() else {
        return;
    };
    for (profile_id, runner) in tunnel.0.all() {
        runner.reset_retry();
        stop_backend(app, &runner).await;
        runner.set_status(app, TunnelStatus::off(&profile_id));
    }
}

/// Kills every wireproxy child synchronously on quit (no orphans, no
/// runtime .conf left behind).
pub fn shutdown_sync(app: &AppHandle) {
    let Some(state) = app.try_state::<Tunnel>() else { return };
    for (profile_id, runner) in state.0.all() {
        runner.reset_retry();
        stop_backend_sync(&runner);
        *runner.status.lock().expect("tunnel status poisoned") = TunnelStatus::off(&profile_id);
    }
}

fn stop_backend_sync(runner: &Arc<Runner>) {
    runner.generation.fetch_add(1, Ordering::SeqCst);
    let backend = runner.backend.lock().expect("tunnel backend poisoned").take();
    if let Some(mut backend) = backend {
        let _ = backend.child.kill();
        let _ = backend.child.wait();
        let _ = fs::remove_file(&backend.runtime_file);
    }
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

/// Reads the exit IP + country through the local SOCKS port.
pub async fn test_exit_ip(port: u16) -> ExitIpResult {
    let upstream = Upstream {
        kind: Kind::Socks5,
        host: "127.0.0.1".into(),
        port,
        username: None,
        password: None,
    };
    match crate::proxies::exit_info_through(&upstream, true).await {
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

    #[test]
    fn free_port_is_bindable() {
        let port = free_local_port().unwrap();
        assert!(port > 0);
        assert!(port_is_free(port));
    }

    #[test]
    fn log_sanitizer_hides_keys() {
        let line = "key YAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk= gagal di jp-free-01";
        let safe = sanitize_log(line);
        assert!(!safe.contains("YAnz5TF"));
        assert!(safe.contains("***"));
        assert!(safe.contains("jp-free-01"));
    }

    #[test]
    fn backoff_series() {
        let secs = |n: u32| backoff_for(n).as_secs();
        assert_eq!(secs(0), 2);
        assert_eq!(secs(1), 5);
        assert_eq!(secs(2), 10);
        assert_eq!(secs(3), 20);
        assert_eq!(secs(99), 20);
    }

    #[test]
    fn wake_gap_detection() {
        let now = SystemTime::now();
        assert!(!wake_gap_exceeded(now, now - Duration::from_secs(10), 30_000));
        assert!(wake_gap_exceeded(now, now - Duration::from_secs(120), 30_000));
        assert!(wake_gap_exceeded(now, now + Duration::from_secs(60), 30_000));
    }

    #[test]
    fn disconnect_cancels_retry() {
        let runner = Runner::default();
        runner.note_connect_intent(true);
        runner.had_online.store(true, Ordering::SeqCst);
        runner.schedule_retry();
        assert!(runner.wants_retry());
        assert!(!runner.retry_due());
        runner.retry_now();
        assert!(runner.retry_due());
        runner.reset_retry();
        assert!(!runner.wants_retry());
        assert!(!runner.retry_due());
        assert!(!runner.desired.load(Ordering::SeqCst));
        assert_eq!(runner.failures.load(Ordering::SeqCst), 0);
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
