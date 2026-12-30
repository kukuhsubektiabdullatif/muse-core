//! Kelompok kuota Webshare (fork addition).
//!
//! Satu kelompok = satu akun Webshare = satu API key = satu jatah bandwidth
//! (mis. 1 GB untuk 10 proxy). API key disimpan terenkripsi DPAPI lewat
//! `secrets::seal` di `quota-groups.json` (app data dir) dan tidak pernah
//! dikirim ke UI atau dilog. Angka resmi (terpakai/kuota/reset/host) diambil
//! dari API Webshare saat kelompok ditambah/di-refresh; kegagalan API
//! mempertahankan data lama dengan tanda basi + pesan error terakhir.

use crate::proxies::GroupProxyInput;
use crate::secrets;
use crate::webshare;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const LIST_URL: &str =
    "https://proxy.webshare.io/api/v2/proxy/list/?mode=direct&page=1&page_size=25";
const SUBSCRIPTION_URL: &str = "https://proxy.webshare.io/api/v2/subscription/";
const STATS_URL: &str = "https://proxy.webshare.io/api/v2/stats/aggregate/";
/// Detail plan (docs apidocs.webshare.io/subscription/plan): subscription
/// hanya membawa id plan skalar di field `plan`; bandwidth_limit (GB) ada
/// di objek plan dari endpoint ini.
const PLAN_DETAIL_URL: &str = "https://proxy.webshare.io/api/v2/subscription/plan/";
const PLAN_LIST_URL: &str = "https://proxy.webshare.io/api/v2/subscription/plan/";
const CONFIG_URL: &str = "https://proxy.webshare.io/api/v2/proxy/config/status/";
/// Data resmi dianggap basi sesudah 30 menit.
pub const STALE_SECS: u64 = 30 * 60;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupStored {
    id: String,
    name: String,
    /// API key terenkripsi DPAPI (`enc:<base64>`; `plain:` fallback lama).
    #[serde(alias = "sealedKey")]
    dpapi_blob: String,
    /// SHA-256 API key (hex) untuk deteksi duplikat; bukan key-nya.
    #[serde(default)]
    api_key_hash: String,
    /// DPAPI gagal didekripsi: kelompok perlu API key dimasukkan ulang.
    #[serde(default)]
    needs_key: bool,
    /// Kegagalan refresh berturut (backoff sinkronisasi).
    #[serde(default)]
    fail_count: u32,
    #[serde(default)]
    next_retry_unix: u64,
    #[serde(default)]
    hosts: Vec<String>,
    #[serde(default)]
    used_bytes: u64,
    #[serde(default)]
    quota_bytes: u64,
    /// True bila used_bytes berasal dari bandwidth_projected, bukan total.
    #[serde(default)]
    projected: bool,
    #[serde(default)]
    period_start: String,
    #[serde(default)]
    period_end: String,
    #[serde(default)]
    updated_at_unix: u64,
    #[serde(default)]
    last_error: String,
    /// True hanya bila angka resmi stats berhasil dibaca; UI tidak boleh
    /// menampilkan used_bytes (0) sebagai angka resmi bila false.
    #[serde(default)]
    official_ok: bool,
}

/// Bentuk yang dikirim ke UI — tanpa API key dalam bentuk apa pun.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    pub id: String,
    pub name: String,
    pub hosts: Vec<String>,
    pub used_bytes: u64,
    pub quota_bytes: u64,
    pub projected: bool,
    pub period_start: String,
    pub period_end: String,
    pub updated_at_unix: u64,
    pub stale: bool,
    pub last_error: String,
    pub official_ok: bool,
    pub needs_key: bool,
    /// Data terakhir tampil tapi sinkronisasi gagal/basi.
    pub degraded: bool,
    pub next_retry_unix: u64,
}

struct Store {
    file: Option<PathBuf>,
    groups: Vec<GroupStored>,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Store { file: None, groups: Vec::new() }))
}

/// Muat kelompok tersimpan. Panggil sekali saat startup.
pub fn init(data_dir: &std::path::Path) {
    let file = data_dir.join("quota-groups.json");
    let groups = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<GroupStored>>(&text).ok())
        .unwrap_or_default();
    let mut s = store().lock().expect("quota groups poisoned");
    s.file = Some(file);
    s.groups = groups;
}

fn save(s: &Store) {
    let _ = save_result(s);
}

fn save_result(s: &Store) -> Result<(), String> {
    let Some(file) = &s.file else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(&s.groups)
        .map_err(|e| format!("gagal menyimpan kelompok kuota: {e}"))?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("gagal menyimpan kelompok kuota: {e}"))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("gagal menyimpan kelompok kuota: {e}"))
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn view(g: &GroupStored) -> GroupView {
    GroupView {
        id: g.id.clone(),
        name: g.name.clone(),
        hosts: g.hosts.clone(),
        used_bytes: g.used_bytes,
        quota_bytes: g.quota_bytes,
        projected: g.projected,
        period_start: g.period_start.clone(),
        period_end: g.period_end.clone(),
        updated_at_unix: g.updated_at_unix,
        stale: g.updated_at_unix == 0 || now_unix().saturating_sub(g.updated_at_unix) > STALE_SECS,
        last_error: g.last_error.clone(),
        official_ok: g.official_ok,
        needs_key: g.needs_key,
        degraded: g.needs_key
            || !g.last_error.is_empty()
            || g.updated_at_unix == 0
            || now_unix().saturating_sub(g.updated_at_unix) > STALE_SECS,
        next_retry_unix: g.next_retry_unix,
    }
}

pub fn list() -> Vec<GroupView> {
    store().lock().expect("quota groups poisoned").groups.iter().map(view).collect()
}

fn validate_key(key: &str) -> Result<&str, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("API key Webshare wajib diisi".into());
    }
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) || key.chars().count() > 256 {
        return Err("API key Webshare tidak valid".into());
    }
    Ok(key)
}

/// Hasil pengambilan data resmi satu kelompok.
struct Official {
    hosts: Vec<String>,
    proxies: Vec<GroupProxyInput>,
    used_bytes: Option<u64>,
    quota_bytes: u64,
    projected: bool,
    period_start: String,
    period_end: String,
    /// Error non-fatal (subscription/stats gagal, host tetap dapat).
    soft_error: String,
}

fn get_ok(url: &str, key: &str) -> Result<String, String> {
    let reply = webshare::https_get_token(url, key)?;
    if reply.status != 200 {
        return Err(webshare::describe_error(reply.status, &reply.body));
    }
    Ok(reply.body)
}

/// Ambil host + plan + pemakaian resmi. `strict` (tambah kelompok baru):
/// semua tahap wajib berhasil, gagal = error dan tidak ada yang tersimpan.
/// Refresh (tidak strict): daftar proxy wajib, sisanya data sebagian.
fn fetch_official(key: &str, strict: bool) -> Result<Official, String> {
    let list_body = get_ok(LIST_URL, key)?;
    let hosts = parse_hosts(&list_body);
    let mut proxies = parse_group_proxies(&list_body, None);
    if proxies.iter().any(|p| p.user.is_empty() || p.pass.is_empty()) {
        // Kredensial bersama plan mengisi entri yang kosong.
        if let Ok(config_body) = get_ok(CONFIG_URL, key) {
            proxies = parse_group_proxies(&list_body, Some(&config_body));
        }
    }
    if strict {
        if proxies.is_empty() {
            return Err("daftar proxy Webshare kosong, kelompok tidak dibuat".into());
        }
        if proxies.iter().any(|p| p.user.is_empty() || p.pass.is_empty() || p.port == 0) {
            return Err(
                "kredensial proxy Webshare tidak lengkap, kelompok tidak dibuat".into(),
            );
        }
    }
    let mut official = Official {
        hosts,
        proxies,
        used_bytes: None,
        quota_bytes: 0,
        projected: false,
        period_start: String::new(),
        period_end: String::new(),
        soft_error: String::new(),
    };
    let parsed = match get_ok(SUBSCRIPTION_URL, key).and_then(|b| parse_plans_diag(&b)) {
        Ok(parsed) => parsed,
        Err(e) => {
            if strict {
                return Err(format!("gagal membaca paket Webshare: {e}"));
            }
            official.soft_error = format!("gagal membaca paket Webshare: {e}");
            return Ok(official);
        }
    };
    let mut plans = parsed.plans;
    let plan_diag = enrich_plan_quotas(key, &mut plans);
    // Subscription bisa berisi beberapa plan (lama/tidak aktif ikut terbawa);
    // plan pertama hasil urutan bukan selalu yang boleh diakses stats-nya
    // ("You do not have access to the target plan"). Coba tiap plan, lalu
    // terakhir tanpa plan_id memakai tanggal plan utama.
    let primary = &plans[0];
    official.quota_bytes = primary.quota_bytes;
    official.period_start = primary.period_start.clone();
    official.period_end = primary.period_end.clone();
    let mut last_err = String::new();
    let mut attempts: Vec<(String, Option<&Plan>)> =
        plans.iter().map(|plan| (stats_url(plan), Some(plan))).collect();
    attempts.push((stats_url_no_plan(primary), None));
    for (url, plan) in attempts {
        match get_ok(&url, key).and_then(|b| parse_stats(&b)) {
            Ok((used, projected)) => {
                official.used_bytes = Some(used);
                official.projected = projected;
                if let Some(plan) = plan {
                    official.quota_bytes = plan.quota_bytes;
                    official.period_start = plan.period_start.clone();
                    official.period_end = plan.period_end.clone();
                }
                if official.quota_bytes == 0 {
                    let msg = format!(
                        "pemakaian resmi terbaca, tapi batas kuota plan tidak ditemukan \
                         (dicari bandwidth_limit di detail plan; {plan_diag}; \
                         kunci tingkat atas subscription: {}; kunci objek terdalam: {})",
                        parsed.top_keys, parsed.deepest_keys
                    );
                    if strict {
                        return Err(msg);
                    }
                    official.soft_error = msg;
                }
                return Ok(official);
            }
            Err(e) => last_err = e,
        }
    }
    if strict {
        return Err(format!("gagal membaca pemakaian Webshare: {last_err}"));
    }
    official.soft_error = format!("gagal membaca pemakaian Webshare: {last_err}");
    Ok(official)
}

fn plan_detail_url(plan_id: &str) -> String {
    format!("{PLAN_DETAIL_URL}{}/", encode_query(plan_id))
}

/// Parse detail plan: bandwidth_limit dalam GB (0 = unlimited menurut docs,
/// diperlakukan 0 = belum terbaca agar UI tidak menampilkan sisa palsu).
fn parse_plan_detail(body: &str) -> Result<u64, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "respons detail plan tidak terbaca".to_string())?;
    for item in items(&value) {
        if let Some(limit) = LIMIT_FIELDS.iter().find_map(|k| as_f64(item.get(k))) {
            return Ok(quota_from_limit(limit));
        }
    }
    Err(format!(
        "bandwidth_limit tidak ada di detail plan (kunci respons: {})",
        top_keys(&value)
    ))
}

/// Dari daftar plan, ambil kuota plan dengan id cocok, atau plan aktif
/// pertama berkuota bila id tidak ketemu.
fn parse_plan_list_quota(body: &str, plan_id: &str) -> Result<u64, String> {
    let plans = parse_plans(body)?;
    if let Some(plan) = plans.iter().find(|p| p.id == plan_id && p.quota_bytes > 0) {
        return Ok(plan.quota_bytes);
    }
    plans
        .iter()
        .find(|p| p.active && p.quota_bytes > 0)
        .map(|p| p.quota_bytes)
        .ok_or_else(|| "bandwidth_limit tidak ada di daftar plan".to_string())
}

/// Subscription tidak membawa bandwidth_limit; ambil dari detail plan per
/// id unik yang kuotanya masih 0. Detail 404/gagal -> fallback daftar plan.
/// Mengembalikan catatan diagnostik (status HTTP + kunci) bila tetap gagal.
fn enrich_plan_quotas(key: &str, plans: &mut [Plan]) -> String {
    let mut diag = String::new();
    let mut tried: Vec<String> = Vec::new();
    for plan in plans.iter_mut() {
        if plan.quota_bytes > 0 || plan.id.is_empty() || tried.contains(&plan.id) {
            continue;
        }
        tried.push(plan.id.clone());
        let quota = match get_ok(&plan_detail_url(&plan.id), key)
            .and_then(|b| parse_plan_detail(&b))
        {
            Ok(q) if q > 0 => Ok(q),
            Ok(_) => Err("detail plan bandwidth_limit 0/kosong".to_string()),
            Err(e) => {
                let detail_err = e;
                get_ok(PLAN_LIST_URL, key)
                    .and_then(|b| parse_plan_list_quota(&b, &plan.id))
                    .map_err(|list_err| {
                        format!("detail plan gagal: {detail_err}; daftar plan gagal: {list_err}")
                    })
            }
        };
        match quota {
            Ok(q) => plan.quota_bytes = q,
            Err(e) => diag = e,
        }
    }
    // Plan duplikat id sama ikut terisi.
    let filled: Vec<(String, u64)> = plans
        .iter()
        .filter(|p| p.quota_bytes > 0)
        .map(|p| (p.id.clone(), p.quota_bytes))
        .collect();
    for plan in plans.iter_mut() {
        if plan.quota_bytes == 0 {
            if let Some((_, q)) = filled.iter().find(|(id, _)| *id == plan.id) {
                plan.quota_bytes = *q;
            }
        }
    }
    if diag.is_empty() {
        "detail plan tidak dicoba".to_string()
    } else {
        diag
    }
}

fn apply(g: &mut GroupStored, official: Official) {
    g.hosts = official.hosts;
    // Stats gagal: pertahankan angka resmi lama, tandai belum terbaca.
    if let Some(used) = official.used_bytes {
        g.used_bytes = used;
    }
    g.official_ok = official.used_bytes.is_some();
    g.quota_bytes = official.quota_bytes;
    g.projected = official.projected;
    g.period_start = official.period_start;
    g.period_end = official.period_end;
    g.updated_at_unix = now_unix();
    g.last_error = official.soft_error;
    if g.last_error.is_empty() {
        g.fail_count = 0;
        g.next_retry_unix = 0;
    }
    g.needs_key = false;
}

/// Backoff sinkronisasi: 1, 2, 4, ... maks 30 menit.
fn backoff_secs(fail_count: u32) -> u64 {
    let shift = fail_count.saturating_sub(1).min(5);
    (60u64 << shift).min(30 * 60)
}

fn mark_failure(g: &mut GroupStored, error: String) {
    g.fail_count = g.fail_count.saturating_add(1);
    g.next_retry_unix = now_unix() + backoff_secs(g.fail_count);
    g.last_error = error;
}

/// Kelompok siap commit: data resmi + proxy sudah ter-fetch dan tervalidasi
/// di memori, belum ada yang tersimpan (transaksi all-or-nothing).
pub struct PreparedAdd {
    group: GroupStored,
    pub proxies: Vec<GroupProxyInput>,
}

impl PreparedAdd {
    pub fn group_id(&self) -> &str {
        &self.group.id
    }
}

/// Hash kelompok lama yang belum punya api_key_hash: turunkan dari blob
/// bila masih bisa dibuka, agar duplikat key tetap terdeteksi.
fn stored_hash(g: &GroupStored) -> String {
    if !g.api_key_hash.is_empty() {
        return g.api_key_hash.clone();
    }
    secrets::unseal(&g.dpapi_blob).map(|k| sha256_hex(k.as_bytes())).unwrap_or_default()
}

fn check_duplicate(name: &str, hash: &str, except_id: Option<&str>) -> Result<(), String> {
    let s = store().lock().expect("quota groups poisoned");
    for g in &s.groups {
        if Some(g.id.as_str()) == except_id {
            continue;
        }
        if g.name.eq_ignore_ascii_case(name) {
            return Err(format!("kelompok \"{name}\" sudah ada"));
        }
        if !hash.is_empty() && stored_hash(g) == hash {
            return Err(format!(
                "API key ini sudah terhubung ke kelompok \"{}\"; satu akun Webshare tidak dibuatkan kelompok kedua agar kuotanya tidak dihitung dobel",
                g.name
            ));
        }
    }
    Ok(())
}

/// Tahap 1 tambah kelompok (blocking): validasi + fetch semua data resmi.
/// Gagal di tahap ini = tidak ada yang tersimpan, key tidak masuk DPAPI.
pub fn prepare_add(name: &str, api_key: &str) -> Result<PreparedAdd, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("nama kelompok wajib diisi".into());
    }
    let key = validate_key(api_key)?;
    let hash = sha256_hex(key.as_bytes());
    check_duplicate(name, &hash, None)?;
    let official = fetch_official(key, true)?;
    let proxies = official.proxies.clone();
    let dpapi_blob = secrets::seal(key).ok_or("gagal menyimpan API key Webshare")?;
    let mut group = GroupStored {
        id: format!("grp-{}", now_unix()),
        name: name.to_string(),
        dpapi_blob,
        api_key_hash: hash,
        ..GroupStored::default()
    };
    apply(&mut group, official);
    Ok(PreparedAdd { group, proxies })
}

/// Tahap 2: simpan kelompok sesudah impor pool berhasil. Gagal simpan =
/// kelompok tidak jadi (pemanggil me-rollback pool).
pub fn commit_add(mut prepared: PreparedAdd) -> Result<Vec<GroupView>, String> {
    check_duplicate(&prepared.group.name, &prepared.group.api_key_hash, None)?;
    let mut s = store().lock().expect("quota groups poisoned");
    let mut n = 1;
    while s.groups.iter().any(|g| g.id == prepared.group.id) {
        n += 1;
        prepared.group.id = format!("grp-{}-{n}", now_unix());
    }
    s.groups.push(prepared.group);
    if let Err(e) = save_result(&s) {
        s.groups.pop();
        return Err(e);
    }
    Ok(s.groups.iter().map(view).collect())
}

/// Hasil refresh: tampilan kelompok + proxy segar untuk sinkron pool
/// (None bila daftar proxy gagal diambil: pool tidak disentuh).
pub struct RefreshOutcome {
    pub groups: Vec<GroupView>,
    pub sync: Option<(String, Vec<GroupProxyInput>)>,
}

/// Refresh satu kelompok. Kegagalan API tidak menghapus data lama: pesan
/// error + backoff disimpan dan data tampil basi/degraded. DPAPI gagal
/// dibuka = kelompok ditandai perlu API key ulang, tidak dihapus.
/// `force` false menghormati backoff (refresh otomatis panel). Blocking.
pub fn refresh(id: &str, force: bool) -> Result<RefreshOutcome, String> {
    let (blob, next_retry) = {
        let s = store().lock().expect("quota groups poisoned");
        s.groups
            .iter()
            .find(|g| g.id == id)
            .map(|g| (g.dpapi_blob.clone(), g.next_retry_unix))
            .ok_or("kelompok tidak ditemukan")?
    };
    if !force && next_retry > now_unix() {
        return Ok(RefreshOutcome { groups: list(), sync: None });
    }
    let Some(key) = secrets::unseal(&blob) else {
        let mut s = store().lock().expect("quota groups poisoned");
        if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
            g.needs_key = true;
            mark_failure(
                g,
                "API key kelompok ini tidak bisa dibuka di PC ini (DPAPI); masukkan API key ulang untuk kelompok ini".into(),
            );
        }
        save(&s);
        return Ok(RefreshOutcome {
            groups: s.groups.iter().map(view).collect(),
            sync: None,
        });
    };
    match fetch_official(&key, false) {
        Ok(official) => {
            let sync = Some((id.to_string(), official.proxies.clone()));
            let mut s = store().lock().expect("quota groups poisoned");
            if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
                let soft = official.soft_error.clone();
                apply(g, official);
                if !soft.is_empty() {
                    mark_failure(g, soft);
                }
                if g.api_key_hash.is_empty() {
                    g.api_key_hash = sha256_hex(key.as_bytes());
                }
            }
            save(&s);
            Ok(RefreshOutcome { groups: s.groups.iter().map(view).collect(), sync })
        }
        Err(e) => {
            let mut s = store().lock().expect("quota groups poisoned");
            if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
                mark_failure(g, e);
            }
            save(&s);
            Ok(RefreshOutcome {
                groups: s.groups.iter().map(view).collect(),
                sync: None,
            })
        }
    }
}

/// Masukkan API key ulang untuk kelompok yang blob-nya tidak bisa dibuka
/// (atau ganti key). Key divalidasi fetch strict dulu; gagal = key lama
/// dan data lama tetap. Blocking.
pub fn rekey(id: &str, api_key: &str) -> Result<RefreshOutcome, String> {
    let key = validate_key(api_key)?;
    let hash = sha256_hex(key.as_bytes());
    let name = {
        let s = store().lock().expect("quota groups poisoned");
        s.groups
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.name.clone())
            .ok_or("kelompok tidak ditemukan")?
    };
    check_duplicate(&name, &hash, Some(id))?;
    let official = fetch_official(key, true)?;
    let sync = Some((id.to_string(), official.proxies.clone()));
    let blob = secrets::seal(key).ok_or("gagal menyimpan API key Webshare")?;
    let mut s = store().lock().expect("quota groups poisoned");
    if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
        g.dpapi_blob = blob;
        g.api_key_hash = hash;
        apply(g, official);
    }
    save_result(&s)?;
    Ok(RefreshOutcome { groups: s.groups.iter().map(view).collect(), sync })
}

/// Catat error sinkron pool ke kelompok (data resmi tetap tampil).
pub fn mark_error(id: &str, error: String) -> Vec<GroupView> {
    let mut s = store().lock().expect("quota groups poisoned");
    if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
        mark_failure(g, error);
    }
    save(&s);
    s.groups.iter().map(view).collect()
}

/// Ganti nama kelompok saja: API key, proxy, dan akun tidak disentuh.
pub fn rename(id: &str, name: &str) -> Result<Vec<GroupView>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("nama kelompok tidak boleh kosong".into());
    }
    check_duplicate(name, "", Some(id))?;
    let mut s = store().lock().expect("quota groups poisoned");
    let Some(g) = s.groups.iter_mut().find(|g| g.id == id) else {
        return Err("kelompok tidak ditemukan".into());
    };
    let old = std::mem::replace(&mut g.name, name.to_string());
    if let Err(e) = save_result(&s) {
        if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
            g.name = old;
        }
        return Err(e);
    }
    Ok(s.groups.iter().map(view).collect())
}

pub fn remove(id: &str) -> Vec<GroupView> {
    let mut s = store().lock().expect("quota groups poisoned");
    s.groups.retain(|g| g.id != id);
    save(&s);
    s.groups.iter().map(view).collect()
}

// ---------------------------------------------------------------------------
// Parser defensif (bentuk respons Webshare bisa list / {results:[...]} /
// objek tunggal; angka bisa number atau string).
// ---------------------------------------------------------------------------

fn parse_hosts(body: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let mut hosts: Vec<String> = items(&value)
        .iter()
        .filter_map(|item| {
            item.get("proxy_address")
                .and_then(|v| v.as_str())
                .map(|h| h.trim().to_string())
                .filter(|h| !h.is_empty())
        })
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}


/// Proxy lengkap dari daftar Webshare (host/port/kredensial/negara).
/// Kredensial bersama dari config plan mengisi entri yang kosong.
/// Password tidak pernah masuk log/UI; hanya diteruskan ke pool untuk
/// di-seal DPAPI.
fn parse_group_proxies(list_body: &str, config_body: Option<&str>) -> Vec<GroupProxyInput> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(list_body) else {
        return Vec::new();
    };
    let (cfg_user, cfg_pass) = config_body
        .and_then(|b| serde_json::from_str::<serde_json::Value>(b).ok())
        .map(|v| (as_string(v.get("username")), as_string(v.get("password"))))
        .unwrap_or_default();
    let mut out: Vec<GroupProxyInput> = Vec::new();
    for item in items(&value) {
        let host = as_string(item.get("proxy_address")).to_lowercase();
        if host.is_empty() {
            continue;
        }
        let port = as_f64(item.get("port")).unwrap_or(0.0) as u16;
        let user = as_string(item.get("username"));
        let pass = as_string(item.get("password"));
        let input = GroupProxyInput {
            host,
            port,
            user: if user.is_empty() { cfg_user.clone() } else { user },
            pass: if pass.is_empty() { cfg_pass.clone() } else { pass },
            negara: as_string(item.get("country_code")).to_uppercase(),
        };
        if !out.iter().any(|p: &GroupProxyInput| p.canonical() == input.canonical()) {
            out.push(input);
        }
    }
    out
}

/// SHA-256 hex (implementasi kecil tanpa dependency baru; hanya untuk
/// hash deteksi duplikat API key, bukan untuk menyimpan key).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, val) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(val);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

fn items(value: &serde_json::Value) -> Vec<serde_json::Value> {
    if let Some(arr) = value.as_array() {
        return arr.clone();
    }
    if let Some(arr) = value.get("results").and_then(|v| v.as_array()) {
        return arr.clone();
    }
    if let Some(data) = value.get("data") {
        if let Some(arr) = data.as_array() {
            return arr.clone();
        }
        if data.is_object() {
            return vec![data.clone()];
        }
    }
    vec![value.clone()]
}

fn as_f64(value: Option<&serde_json::Value>) -> Option<f64> {
    match value {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn as_string(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub id: String,
    pub quota_bytes: u64,
    pub period_start: String,
    pub period_end: String,
    pub active: bool,
    /// Nama kunci JSON plan (diagnosis panel, tanpa nilai).
    pub keys: Vec<String>,
}

fn plan_active(item: &serde_json::Value) -> bool {
    for key in ["is_active", "active"] {
        if let Some(v) = item.get(key).and_then(|v| v.as_bool()) {
            return v;
        }
    }
    let status = first_string(item, &["status", "state"]).to_lowercase();
    if status.is_empty() {
        return true; // tidak dinyatakan = anggap aktif
    }
    matches!(status.as_str(), "active" | "paid" | "trial" | "free")
}

const LIMIT_FIELDS: &[&str] = &[
    "bandwidth_limit",
    "bandwidth_limit_gb",
    "bandwidth_gb",
    "bandwidth",
    "limit",
    "quota",
];
const END_FIELDS: &[&str] = &["end_date", "period_end", "expires_at"];
const START_FIELDS: &[&str] = &["start_date", "period_start", "created_at"];
/// Kedalaman maksimum penelusuran subscription bersarang.
const MAX_PLAN_DEPTH: usize = 6;

/// Konteks plan dari objek induk (id/tanggal bisa di luar, batas di dalam).
#[derive(Clone, Default)]
struct Inherited {
    id: String,
    period_start: String,
    period_end: String,
}

/// Hasil parse subscription + bahan diagnosis (nama kunci saja, tanpa nilai).
pub struct PlansParsed {
    pub plans: Vec<Plan>,
    pub top_keys: String,
    pub deepest_keys: String,
}

fn quota_from_limit(limit: f64) -> u64 {
    // Asumsi satuan: nilai kecil = GB (dokumentasi Webshare);
    // nilai sangat besar hanya masuk akal sebagai byte.
    if limit > 10_000.0 {
        limit as u64
    } else if limit > 0.0 {
        (limit * 1024.0 * 1024.0 * 1024.0) as u64
    } else {
        0
    }
}

/// Telusuri JSON subscription mencari objek plan di kedalaman berapa pun:
/// objek berkualifikasi bila punya id/plan_id (sendiri atau warisan induk)
/// DAN field batas kuota atau tanggal akhir. Bentuk nyata bisa
/// {plans:[...]}, {subscription:{plan:{...}}}, {results:[{plan:{...}}]},
/// atau objek tunggal tingkat atas — parser lama hanya melihat satu lapis
/// sehingga plan bersarang lolos dan kunci diagnostiknya kosong.
fn collect_plans(
    value: &serde_json::Value,
    depth: usize,
    inherited: &Inherited,
    out: &mut Vec<Plan>,
    deepest: &mut (usize, String),
) {
    if depth > MAX_PLAN_DEPTH {
        return;
    }
    match value {
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_plans(item, depth + 1, inherited, out, deepest);
            }
        }
        serde_json::Value::Object(map) => {
            if !map.is_empty() && depth >= deepest.0 {
                *deepest = (depth, map.keys().cloned().collect::<Vec<_>>().join(", "));
            }
            // Bentuk nyata subscription: {id, plan:<id skalar>, start_date,
            // end_date, ...} — id di situ id subscription, bukan plan.
            let plan_scalar = match value.get("plan") {
                Some(v) if v.is_number() || v.is_string() => as_string(Some(v)),
                _ => String::new(),
            };
            let own_id = plan_scalar
                .if_empty_then(|| as_string(value.get("plan_id")))
                .if_empty_then(|| as_string(value.get("id")));
            let id = if own_id.is_empty() { inherited.id.clone() } else { own_id };
            let period_start = first_string(value, START_FIELDS)
                .if_empty_then(|| inherited.period_start.clone());
            let period_end =
                first_string(value, END_FIELDS).if_empty_then(|| inherited.period_end.clone());
            let limit = LIMIT_FIELDS.iter().find_map(|k| as_f64(value.get(k)));
            if !id.is_empty() && (limit.is_some() || !period_end.is_empty()) {
                out.push(Plan {
                    id: id.clone(),
                    quota_bytes: quota_from_limit(limit.unwrap_or(0.0)),
                    period_start: period_start.clone(),
                    period_end: period_end.clone(),
                    active: plan_active(value),
                    keys: map.keys().cloned().collect(),
                });
            }
            let child_inherited = Inherited { id, period_start, period_end };
            for child in map.values() {
                if child.is_object() || child.is_array() {
                    collect_plans(child, depth + 1, &child_inherited, out, deepest);
                }
            }
        }
        _ => {}
    }
}

/// Semua plan dari subscription, terurut: aktif dulu, lalu yang
/// bandwidth_limit-nya masuk akal (>0), lalu period_end paling akhir.
/// Bila tidak ada kandidat, satu plan kosong tetap dikembalikan agar
/// stats tanpa plan_id masih bisa dicoba; diagnosisnya di PlansParsed.
pub fn parse_plans_diag(body: &str) -> Result<PlansParsed, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "respons paket Webshare tidak terbaca".to_string())?;
    let mut plans = Vec::new();
    let mut deepest = (0usize, String::new());
    collect_plans(&value, 0, &Inherited::default(), &mut plans, &mut deepest);
    // Objek induk dan anaknya bisa menghasilkan plan yang sama.
    let mut seen = std::collections::HashSet::new();
    plans.retain(|p| seen.insert((p.id.clone(), p.quota_bytes, p.period_end.clone())));
    plans.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then((b.quota_bytes > 0).cmp(&(a.quota_bytes > 0)))
            .then(b.period_end.cmp(&a.period_end))
    });
    if plans.is_empty() {
        plans.push(Plan {
            id: String::new(),
            quota_bytes: 0,
            period_start: String::new(),
            period_end: String::new(),
            active: true,
            keys: Vec::new(),
        });
    }
    Ok(PlansParsed {
        plans,
        top_keys: top_keys(&value),
        deepest_keys: if deepest.1.is_empty() { "(tidak ada objek)".into() } else { deepest.1 },
    })
}

pub fn parse_plans(body: &str) -> Result<Vec<Plan>, String> {
    parse_plans_diag(body).map(|p| p.plans)
}

/// Subscription: plan utama (aktif, kuota masuk akal, siklus berjalan).
pub fn parse_subscription(body: &str) -> Result<Plan, String> {
    parse_plans(body).map(|mut plans| plans.remove(0))
}

trait IfEmptyThen {
    fn if_empty_then(self, f: impl FnOnce() -> String) -> String;
}
impl IfEmptyThen for String {
    fn if_empty_then(self, f: impl FnOnce() -> String) -> String {
        if self.is_empty() { f() } else { self }
    }
}

fn first_string(item: &serde_json::Value, keys: &[&str]) -> String {
    keys.iter().map(|k| as_string(item.get(k))).find(|s| !s.is_empty()).unwrap_or_default()
}

fn stats_url(plan: &Plan) -> String {
    let mut url = format!(
        "{STATS_URL}?timestamp__gte={}&timestamp__lte={}",
        encode_query(&iso_start(&plan.period_start)),
        encode_query(&iso_end(&plan.period_end)),
    );
    if !plan.id.is_empty() {
        url.push_str(&format!("&plan_id={}", encode_query(&plan.id)));
    }
    url
}

fn stats_url_no_plan(plan: &Plan) -> String {
    format!(
        "{STATS_URL}?timestamp__gte={}&timestamp__lte={}",
        encode_query(&iso_start(&plan.period_start)),
        encode_query(&iso_end(&plan.period_end)),
    )
}

fn iso_start(raw: &str) -> String {
    if raw.len() == 10 {
        format!("{raw}T00:00:00Z")
    } else {
        raw.to_string()
    }
}

fn iso_end(raw: &str) -> String {
    if raw.len() == 10 {
        format!("{raw}T23:59:59Z")
    } else {
        raw.to_string()
    }
}

fn encode_query(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            _ => format!("%{:02X}", c as u32),
        })
        .collect()
}

/// Field pemakaian yang dicari, urutan prioritas. Satuan diasumsikan byte
/// (dokumentasi Webshare); tidak ada konversi lain tanpa bukti.
const STATS_FIELDS: &[&str] = &[
    "bandwidth_total",
    "total_bandwidth",
    "bandwidth_used",
    "bandwidth",
    "usage",
    "used",
];
const STATS_PROJECTED_FIELDS: &[&str] = &["bandwidth_projected", "projected_bandwidth"];

/// Kandidat objek stats: item langsung + objek bersarang data/stats/bandwidth.
fn stats_candidates(value: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut out = items(value);
    for item in items(value) {
        for key in ["data", "stats", "bandwidth", "usage"] {
            if let Some(nested) = item.get(key).filter(|v| v.is_object()) {
                out.push(nested.clone());
            }
        }
    }
    out
}

fn top_keys(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => map.keys().cloned().collect::<Vec<_>>().join(", "),
        serde_json::Value::Array(arr) => format!("[{} item]", arr.len()),
        _ => "(bukan objek)".into(),
    }
}

/// Stats aggregate: field total diutamakan, projected cadangan.
/// Mengembalikan (used_bytes, projected). Gagal = error menyebut field yang
/// dicari + kunci tingkat atas yang diterima (nama saja, tanpa nilai).
pub fn parse_stats(body: &str) -> Result<(u64, bool), String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "respons pemakaian Webshare tidak terbaca".to_string())?;
    let candidates = stats_candidates(&value);
    for (fields, projected) in [(STATS_FIELDS, false), (STATS_PROJECTED_FIELDS, true)] {
        for field in fields {
            for item in &candidates {
                if let Some(v) = as_f64(item.get(field)) {
                    if v >= 0.0 {
                        return Ok((v as u64, projected));
                    }
                }
            }
        }
    }
    Err(format!(
        "angka pemakaian tidak ditemukan (dicari {}; kunci respons: {})",
        STATS_FIELDS.join("/"),
        top_keys(&value)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn sha256_vektor_standar_dan_duplikat_key() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(sha256_hex(b"key-sama"), sha256_hex(b"key-sama"));
        assert_ne!(sha256_hex(b"key-sama"), sha256_hex(b"key-beda"));
    }

    #[test]
    fn parse_proxy_kelompok_dengan_kredensial_bersama() {
        let list = r#"{"results":[
            {"username":"u1","password":"p1","proxy_address":"1.2.3.4","port":8168,"country_code":"us"},
            {"username":"","password":"","proxy_address":"5.6.7.8","port":9000,"country_code":"de"},
            {"username":"u1","password":"p1","proxy_address":"1.2.3.4","port":8168}
        ]}"#;
        let proxies = parse_group_proxies(list, Some(r#"{"username":"plan","password":"pp"}"#));
        assert_eq!(proxies.len(), 2);
        assert_eq!(proxies[0].canonical(), "http://u1@1.2.3.4:8168");
        assert_eq!(proxies[1].user, "plan");
        assert_eq!(proxies[1].negara, "DE");
    }

    #[test]
    fn backoff_naik_dan_dibatasi() {
        assert_eq!(backoff_secs(1), 60);
        assert_eq!(backoff_secs(2), 120);
        assert_eq!(backoff_secs(3), 240);
        assert_eq!(backoff_secs(99), 30 * 60);
    }

    #[test]
    fn rollback_commit_gagal_simpan_tidak_menyisakan_kelompok() {
        // File di direktori yang tidak ada: save gagal, kelompok tidak jadi.
        let prepared = PreparedAdd {
            group: GroupStored {
                id: "grp-rollback-test".into(),
                name: "RollbackTest".into(),
                dpapi_blob: "plain:eA==".into(),
                api_key_hash: sha256_hex(b"rollback-test"),
                ..GroupStored::default()
            },
            proxies: Vec::new(),
        };
        let before = list().len();
        {
            let mut s = store().lock().expect("quota groups poisoned");
            let old_file = s.file.clone();
            s.file = Some(PathBuf::from("/tidak/ada/dir/quota-groups.json"));
            drop(s);
            let result = commit_add(prepared);
            let mut s = store().lock().expect("quota groups poisoned");
            s.file = old_file;
            assert!(result.is_err());
        }
        assert_eq!(list().len(), before);
        assert!(!list().iter().any(|g| g.name == "RollbackTest"));
    }

    #[test]
    fn rename_kelompok_validasi_dan_persisten_di_store() {
        {
            let mut s = store().lock().expect("quota groups poisoned");
            s.groups.retain(|g| g.id != "grp-rename-test");
            s.groups.push(GroupStored {
                id: "grp-rename-test".into(),
                name: "pejuang caun".into(),
                ..GroupStored::default()
            });
        }
        assert!(rename("grp-rename-test", "  ").is_err());
        assert!(rename("tidak-ada", "x").is_err());
        let views = rename("grp-rename-test", " pejuang cuan ").unwrap();
        assert!(views.iter().any(|g| g.id == "grp-rename-test" && g.name == "pejuang cuan"));
        {
            let mut s = store().lock().expect("quota groups poisoned");
            s.groups.retain(|g| g.id != "grp-rename-test");
        }
    }

    #[test]
    fn hosts_dari_list() {
        let body = r#"{"count":2,"results":[
            {"proxy_address":"1.2.3.4","port":8168},
            {"proxy_address":"5.6.7.8","port":9000},
            {"proxy_address":"1.2.3.4","port":8169}]}"#;
        assert_eq!(parse_hosts(body), vec!["1.2.3.4", "5.6.7.8"]);
        assert!(parse_hosts("bukan json").is_empty());
    }

    #[test]
    fn subscription_list_dan_objek() {
        let list = r#"[{"id":11,"bandwidth_limit":1,"start_date":"2026-12-24","end_date":"2027-01-23"},
                        {"id":9,"bandwidth_limit":1,"start_date":"2026-11-24","end_date":"2026-12-23"}]"#;
        let plan = parse_subscription(list).unwrap();
        assert_eq!(plan.id, "11");
        assert_eq!(plan.quota_bytes, 1024 * 1024 * 1024);
        assert_eq!(plan.period_end, "2027-01-23");

        let obj = r#"{"results":[{"id":"abc","bandwidth_limit":"2.5","period_start":"2026-12-01T00:00:00Z","period_end":"2027-01-01T00:00:00Z"}]}"#;
        let plan = parse_subscription(obj).unwrap();
        assert_eq!(plan.id, "abc");
        assert_eq!(plan.quota_bytes, (2.5 * 1024.0 * 1024.0 * 1024.0) as u64);
    }

    #[test]
    fn stats_total_diutamakan_dari_projected() {
        assert_eq!(
            parse_stats(r#"{"bandwidth_total":935980000,"bandwidth_projected":1200000000}"#).unwrap(),
            (935_980_000, false)
        );
        assert_eq!(
            parse_stats(r#"[{"bandwidth_projected":"450000000"}]"#).unwrap(),
            (450_000_000, true)
        );
        assert!(parse_stats(r#"{"requests":5113}"#).is_err());
    }

    #[test]
    fn subscription_multi_plan_aktif_dulu() {
        // Plan lama berakhir paling akhir tapi tidak aktif: bukan utama,
        // dan semua plan tetap tersedia untuk dicoba stats-nya satu-satu.
        let body = r#"[
            {"id":99,"bandwidth_limit":1,"status":"expired","start_date":"2026-12-28","end_date":"2027-02-27"},
            {"id":11,"bandwidth_limit":1,"status":"active","start_date":"2026-12-28","end_date":"2027-01-27"},
            {"id":12,"bandwidth_limit":0,"is_active":true,"start_date":"2026-12-28","end_date":"2027-01-27"}
        ]"#;
        let plans = parse_plans(body).unwrap();
        assert_eq!(plans.len(), 3);
        assert_eq!(plans[0].id, "11");
        assert_eq!(plans[1].id, "12");
        assert_eq!(plans[2].id, "99");
        assert_eq!(parse_subscription(body).unwrap().id, "11");
        assert!(!stats_url_no_plan(&plans[0]).contains("plan_id"));
    }

    #[test]
    fn stats_varian_bentuk_dan_field() {
        for (body, want) in [
            (r#"{"bandwidth":100}"#, (100, false)),
            (r#"{"total_bandwidth":"200"}"#, (200, false)),
            (r#"{"usage":300}"#, (300, false)),
            (r#"{"used":400}"#, (400, false)),
            (r#"{"results":[{"bandwidth_total":500}]}"#, (500, false)),
            (r#"{"data":{"bandwidth_total":600}}"#, (600, false)),
            (r#"{"data":[{"bandwidth_total":700}]}"#, (700, false)),
            (r#"[{"bandwidth_total":800}]"#, (800, false)),
            (r#"{"stats":{"bandwidth_total":900}}"#, (900, false)),
            (r#"{"projected_bandwidth":1000}"#, (1000, true)),
        ] {
            assert_eq!(parse_stats(body).unwrap(), want, "{body}");
        }
        // Error informatif: menyebut field dicari + kunci diterima.
        let err = parse_stats(r#"{"requests_total":5113,"errors":3}"#).unwrap_err();
        assert!(err.contains("bandwidth_total"), "{err}");
        assert!(err.contains("requests_total"), "{err}");
    }

    #[test]
    fn plan_kuota_varian_field() {
        let p = parse_subscription(r#"[{"id":1,"bandwidth":1,"end_date":"2027-01-27"}]"#).unwrap();
        assert_eq!(p.quota_bytes, 1024 * 1024 * 1024);
        let p = parse_subscription(r#"[{"plan":{"id":2,"bandwidth_limit":1073741824}}]"#).unwrap();
        assert_eq!(p.id, "2");
        assert_eq!(p.quota_bytes, 1073741824);
        let p = parse_subscription(r#"[{"id":3,"end_date":"2027-01-27"}]"#).unwrap();
        assert_eq!(p.quota_bytes, 0);
        assert!(p.keys.iter().any(|k| k == "end_date"));
    }

    #[test]
    fn subscription_bentuk_bersarang() {
        // {plans:[...]}
        let p = parse_subscription(
            r#"{"plans":[{"id":21,"bandwidth_limit":1,"end_date":"2027-01-27"}]}"#,
        )
        .unwrap();
        assert_eq!(p.id, "21");
        assert_eq!(p.quota_bytes, 1024 * 1024 * 1024);
        assert_eq!(p.period_end, "2027-01-27");
        // {subscription:{plan:{...}}}
        let p = parse_subscription(
            r#"{"subscription":{"plan":{"id":22,"bandwidth_limit":1,"end_date":"2027-01-27"}}}"#,
        )
        .unwrap();
        assert_eq!(p.id, "22");
        assert_eq!(p.quota_bytes, 1024 * 1024 * 1024);
        // {results:[{plan:{...}}]} dengan id/tanggal di luar, batas di dalam
        let p = parse_subscription(
            r#"{"results":[{"id":23,"end_date":"2027-01-27","plan":{"bandwidth_limit":1}}]}"#,
        )
        .unwrap();
        assert_eq!(p.id, "23");
        assert_eq!(p.quota_bytes, 1024 * 1024 * 1024);
        // Objek tunggal tingkat atas dengan plan_id
        let p = parse_subscription(
            r#"{"plan_id":24,"bandwidth_limit":1,"start_date":"2026-12-28","end_date":"2027-01-27"}"#,
        )
        .unwrap();
        assert_eq!(p.id, "24");
        assert_eq!(p.quota_bytes, 1024 * 1024 * 1024);
        // Batas tidak ada di mana pun: diagnosis menyebut kunci, bukan kosong
        let parsed = parse_plans_diag(r#"{"subscription":{"status":"active","detail":{"note":"x"}}}"#)
            .unwrap();
        assert_eq!(parsed.plans[0].quota_bytes, 0);
        assert!(parsed.top_keys.contains("subscription"), "{}", parsed.top_keys);
        assert!(parsed.deepest_keys.contains("note"), "{}", parsed.deepest_keys);
    }

    #[test]
    fn subscription_plan_skalar_dan_detail() {
        // Bentuk live 0.4.0: plan = id skalar, tanpa bandwidth_limit.
        let p = parse_subscription(
            r#"{"id":555,"plan":42,"start_date":"2026-12-28","end_date":"2027-01-27","term":"monthly","throttled":false,"will_renew":true}"#,
        )
        .unwrap();
        assert_eq!(p.id, "42");
        assert_eq!(p.quota_bytes, 0);
        assert_eq!(p.period_end, "2027-01-27");
        assert_eq!(
            plan_detail_url("42"),
            "https://proxy.webshare.io/api/v2/subscription/plan/42/"
        );
        // Detail plan menurut docs: bandwidth_limit float GB.
        assert_eq!(
            parse_plan_detail(r#"{"id":42,"status":"active","bandwidth_limit":1.0}"#).unwrap(),
            1024 * 1024 * 1024
        );
        assert_eq!(
            parse_plan_detail(r#"{"id":42,"bandwidth_limit":"2.5"}"#).unwrap(),
            (2.5 * 1024.0 * 1024.0 * 1024.0) as u64
        );
        let err = parse_plan_detail(r#"{"id":42,"status":"active"}"#).unwrap_err();
        assert!(err.contains("bandwidth_limit"), "{err}");
        // Fallback daftar plan paginated.
        let list = r#"{"count":2,"results":[
            {"id":41,"status":"cancelled","bandwidth_limit":50.0},
            {"id":42,"status":"active","bandwidth_limit":1.0}]}"#;
        assert_eq!(parse_plan_list_quota(list, "42").unwrap(), 1024 * 1024 * 1024);
    }

    #[test]
    fn stats_url_terencode() {
        let plan = Plan {
            id: "11".into(),
            quota_bytes: 0,
            period_start: "2026-12-24".into(),
            period_end: "2027-01-23".into(),
            active: true,
            keys: vec![],
        };
        assert_eq!(
            stats_url(&plan),
            "https://proxy.webshare.io/api/v2/stats/aggregate/?timestamp__gte=2026-12-24T00%3A00%3A00Z&timestamp__lte=2027-01-23T23%3A59%3A59Z&plan_id=11"
        );
    }
}
