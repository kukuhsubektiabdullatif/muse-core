//! Kelompok kuota Webshare (fork addition).
//!
//! Satu kelompok = satu akun Webshare = satu API key = satu jatah bandwidth
//! (mis. 1 GB untuk 10 proxy). API key disimpan terenkripsi DPAPI lewat
//! `secrets::seal` di `quota-groups.json` (app data dir) dan tidak pernah
//! dikirim ke UI atau dilog. Angka resmi (terpakai/kuota/reset/host) diambil
//! dari API Webshare saat kelompok ditambah/di-refresh; kegagalan API
//! mempertahankan data lama dengan tanda basi + pesan error terakhir.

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
/// Data resmi dianggap basi sesudah 30 menit.
pub const STALE_SECS: u64 = 30 * 60;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupStored {
    id: String,
    name: String,
    /// API key terenkripsi (`enc:<base64>` DPAPI / `plain:` fallback).
    sealed_key: String,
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
    if let Some(file) = &s.file {
        if let Ok(text) = serde_json::to_string_pretty(&s.groups) {
            let _ = std::fs::write(file, text);
        }
    }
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

/// Ambil host + plan + pemakaian resmi. Daftar proxy wajib berhasil (sekalian
/// memvalidasi API key); subscription/stats gagal = data sebagian + error.
fn fetch_official(key: &str) -> Result<Official, String> {
    let list_body = get_ok(LIST_URL, key)?;
    let hosts = parse_hosts(&list_body);
    let mut official = Official {
        hosts,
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
                    // Stats terbaca tapi batas kuota tidak: jangan senyap,
                    // UI akan menampilkan "belum terbaca" tanpa sebab.
                    official.soft_error = format!(
                        "pemakaian resmi terbaca, tapi batas kuota plan tidak ditemukan \
                         (dicari bandwidth_limit di detail plan; {plan_diag}; \
                         kunci tingkat atas subscription: {}; kunci objek terdalam: {})",
                        parsed.top_keys, parsed.deepest_keys
                    );
                }
                return Ok(official);
            }
            Err(e) => last_err = e,
        }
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
}

/// Tambah kelompok baru. Blocking (jalankan di blocking task).
pub fn add(name: &str, api_key: &str) -> Result<Vec<GroupView>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("nama kelompok wajib diisi".into());
    }
    let key = validate_key(api_key)?;
    {
        let s = store().lock().expect("quota groups poisoned");
        if s.groups.iter().any(|g| g.name.eq_ignore_ascii_case(name)) {
            return Err(format!("kelompok \"{name}\" sudah ada"));
        }
    }
    let official = fetch_official(key)?;
    let sealed_key = secrets::seal(key).ok_or("gagal menyimpan API key Webshare")?;
    let mut group = GroupStored {
        id: format!("grp-{}", now_unix()),
        name: name.to_string(),
        sealed_key,
        ..GroupStored::default()
    };
    apply(&mut group, official);
    let mut s = store().lock().expect("quota groups poisoned");
    // Id unik walau dua kelompok ditambah di detik yang sama.
    let mut n = 1;
    while s.groups.iter().any(|g| g.id == group.id) {
        n += 1;
        group.id = format!("grp-{}-{n}", now_unix());
    }
    s.groups.push(group);
    save(&s);
    Ok(s.groups.iter().map(view).collect())
}

/// Refresh satu kelompok. Kegagalan API tidak menghapus data lama: pesan
/// error disimpan dan data tampil basi. Blocking.
pub fn refresh(id: &str) -> Result<Vec<GroupView>, String> {
    let sealed = {
        let s = store().lock().expect("quota groups poisoned");
        s.groups
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.sealed_key.clone())
            .ok_or("kelompok tidak ditemukan")?
    };
    let key = secrets::unseal(&sealed)
        .ok_or("API key kelompok ini tidak bisa dibaca, hapus lalu tambah ulang")?;
    match fetch_official(&key) {
        Ok(official) => {
            let mut s = store().lock().expect("quota groups poisoned");
            if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
                apply(g, official);
            }
            save(&s);
            Ok(s.groups.iter().map(view).collect())
        }
        Err(e) => {
            let mut s = store().lock().expect("quota groups poisoned");
            if let Some(g) = s.groups.iter_mut().find(|g| g.id == id) {
                g.last_error = e;
            }
            save(&s);
            Ok(s.groups.iter().map(view).collect())
        }
    }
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
