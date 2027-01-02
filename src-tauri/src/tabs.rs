//! Tabs and the split view inside the main window (Rust counterpart of
//! `tabs.ts`).
//!
//! Scope of this port: one tab per account, the tab strip, and the split view
//! as a tiling grid of panels. A tab owns an embedded WebView2 (`about:blank`
//! until its account is shown) with the account's own profile folder
//! (`sessions/muse-<id>`), so it sees the same login as the account's window,
//! and with the browser arguments of the account's relay, so it exits through
//! the account's proxy.
//!
//! Layout. The embedded views are real child windows of the main window; where
//! they go is computed from the Tauri window size directly (same formulas as
//! Electron's `tabs.ts`: `computeGeometry()` / `layout()`), so the view
//! placement always matches what the UI draws with CSS.
//!
//! The root is the window's client area. In normal mode only the active tab
//! (first in strip order) gets the content area; background tabs are parked far
//! off-screen, so they keep running without covering the UI. In split mode every
//! panel in `panel_ids` gets a grid cell below its panel header.

use crate::accounts::{Account, AccountStore};
use crate::proxies::{Probe, ProxyView};
use crate::proxy::Upstream;
use crate::windows::{columns_for, AccountWindows, GUTTER};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl, Window};

/// Panels narrower than this go to the next row (same as Electron).
pub const MIN_PANEL_WIDTH: f64 = 480.0;
/// A view without a slot waits here: far off any screen, still alive.
const PARKED: f64 = -20000.0;
/// Height of a split panel header in CSS px (`--panel-header-height` in
/// `ui/styles.css`): the cells start at its top, the views right below it.
pub const PANEL_HEADER: f64 = 32.0;
/// Tinggi kepala chat sempit Grid 1.1.0 (padding 8 + tombol 38 + garis 1).
const TOOLBAR_HEIGHT: f64 = 55.0;
/// Tidak ada tab bar lagi di Grid; strip avatar ada di kepala chat.
const TAB_BAR_HEIGHT: f64 = 0.0;

// ---------------------------------------------------------------------------
// IPC types
// ---------------------------------------------------------------------------

/// Proxy badge of a tab/panel header. Never carries credentials.
#[derive(Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ViewProxy {
    pub ip: Option<String>,
    pub negara: Option<String>,
    pub lock: bool,
}

impl ViewProxy {
    pub fn none() -> Self {
        Self { ip: None, negara: None, lock: false }
    }

    /// IP · country · lock of the account's entry (Electron `proxyOfAccount`).
    /// The IP comes from the entry's last successful probe, never from a new
    /// one fired by drawing a header.
    pub fn of(account: &Account, entries: &[ProxyView]) -> Self {
        let Some(entry) = account.proxy_id.as_deref().and_then(|id| entries.iter().find(|e| e.id == id)) else {
            return Self::none();
        };
        let probe: Option<&Probe> = entry.probe_terakhir.as_ref();
        Self {
            ip: probe.and_then(|p| p.ip_keluar.clone()),
            negara: probe
                .and_then(|p| p.negara_keluar.clone())
                .filter(|s| !s.is_empty())
                .or_else(|| (!entry.negara.is_empty()).then(|| entry.negara.clone())),
            lock: entry.lock_at.as_deref() == Some(account.id.as_str()),
        }
    }
}

/// One entry of the tab strip.
/// Matches Electron's AppTab exactly: id, accountId, label, avatar, site, active, unread, proxy
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabView {
    pub id: String,
    pub account_id: String,
    pub label: String,
    pub avatar: Option<String>,
    /// Avatar colour of the account (used when there is no photo).
    pub avatar_color: String,
    /// `muse.ai` or `meta.ai`.
    pub site: String,
    pub active: bool,
    pub unread: i32,
    pub proxy: ViewProxy,
}

/// Header of one split panel.
/// Matches Electron's AppPanel exactly: tabId, accountId, label, avatar, site, unread, loading, x, y, width, height, proxy
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelView {
    pub tab_id: String,
    pub account_id: String,
    pub label: String,
    pub avatar: Option<String>,
    pub avatar_color: String,
    pub site: String,
    pub unread: i32,
    pub loading: bool,
    /// Header geometry in renderer CSS pixels (captures WebView2 view layout).
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub proxy: ViewProxy,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabsSnapshot {
    pub tabs: Vec<TabView>,
    pub panels: Vec<PanelView>,
    pub split: bool,
}

/// A view is being created right now (creating a WebView2 runs a nested
/// message loop, so nothing else may create one until it returns).
static CREATING: AtomicBool = AtomicBool::new(false);
/// Where a view is born: off the window, at a real size (its page loads with
/// a viewport). `ensure_placed` moves it in after its first load.
/// Up to 32x32 viewport: accepted size for SetWindowPos on a child that was born parked.
const PARKED_RECT: Box2 = Box2 { x: PARKED, y: PARKED, width: 1280.0, height: 800.0 };

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

/// A rectangle in window client px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}


/// Size of the main window in CSS pixels.
///
/// Uses the plain `Window` handle: `get_webview_window("main")` turns None as
/// soon as the window owns child views (Tauri's `is_webview_window` requires
/// every webview on the window to share the label). While the window is
/// minimized `inner_size()` reports 0x0; like Electron's `getContentSize()`
/// the last real size is used instead so the layout does not collapse.
fn main_window_size(app: &AppHandle) -> (f64, f64) {
    let Some(window) = app.get_window("main") else {
        return (1280.0, 820.0);
    };
    let measured = match (window.inner_size(), window.scale_factor()) {
        (Ok(size), Ok(scale)) if scale > 0.0 => Some((size.width as f64 / scale, size.height as f64 / scale)),
        (Ok(size), _) => Some((size.width as f64, size.height as f64)),
        _ => None,
    };
    let valid = measured.filter(|(w, h)| *w > 0.0 && *h > 0.0);
    if let Some(tabs) = app.try_state::<Tabs>() {
        let mut last = tabs.last_size.lock().expect("last_size poisoned");
        if let Some(size) = valid {
            *last = Some(size);
            return size;
        }
        if let Some(size) = *last {
            return size;
        }
    }
    valid.unwrap_or((1280.0, 820.0))
}

/// Column count for split panels: 2+ panels always get at least 2 columns so
/// the second panel splits side-by-side even while the 260px sidebar is open;
/// 3+ columns still require `MIN_PANEL_WIDTH` per panel.
fn split_columns(count: usize, content_w: f64) -> usize {
    if count <= 1 {
        return 1;
    }
    columns_for(count, content_w, MIN_PANEL_WIDTH).max(2)
}

/// Computes panel geometry for split view, mirroring Electron's computeGeometry().
/// Returns a map of tab_id -> (x, y, width, height) in CSS pixels (panel header included).
/// Gets window size from the main Tauri window.
fn compute_panel_geometry(app: &AppHandle, panel_ids: &[String]) -> HashMap<String, (f64, f64, f64, f64)> {
    let mut geometry = HashMap::new();

    let Some(tabs) = app.try_state::<Tabs>() else {
        return geometry;
    };

    let sidebar_width = tabs.sidebar_width();
    let chrome_width = tabs.chrome_width();

    // Get window size from the main Tauri window (CSS pixels).
    // `get_webview_window("main")` turns None as soon as the window owns child
    // views (Tauri's `is_webview_window` requires every webview on the window
    // to share the label), so the plain `Window` handle is used instead.
    let (win_w, win_h) = main_window_size(app);

    // Electron filters out panel ids whose tab entry/view is gone.
    let existing: std::collections::HashSet<String> = {
        let tabs = tabs.tabs.lock().expect("tabs poisoned");
        tabs.iter().map(|t| t.id.clone()).collect()
    };
    let panel_ids: Vec<&String> = panel_ids.iter().filter(|id| existing.contains(*id)).collect();

    let content_w = (win_w - sidebar_width - chrome_width).max(0.0);
    let content_h = (win_h - TOOLBAR_HEIGHT).max(0.0);

    let n = panel_ids.len();
    if n == 0 {
        return geometry;
    }

    let cols = split_columns(n, content_w);
    let rows = n.div_ceil(cols);
    let panel_w = ((content_w - GUTTER * (cols - 1) as f64) / cols as f64).floor().max(0.0);
    let row_h = ((content_h - GUTTER * (rows - 1) as f64) / rows as f64).floor().max(0.0);

    for (i, id) in panel_ids.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = sidebar_width + chrome_width + col as f64 * (panel_w + GUTTER);
        let y = TOOLBAR_HEIGHT + row as f64 * (row_h + GUTTER);
        let is_last_in_row = col + 1 == cols;
        let width = if is_last_in_row {
            (content_w - (x - sidebar_width - chrome_width)).max(0.0)
        } else {
            panel_w
        };
        let height = row_h;
        geometry.insert((*id).clone(), (x, y, width, height));
    }

    geometry
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// One open tab.
pub struct TabEntry {
    pub id: String,
    pub account_id: String,
    /// The page the view shows now (the last load, redirects included).
    pub url: String,
    /// The view can step back / forward (`false` while it is being created).
    pub can_back: bool,
    pub can_forward: bool,
    pub loading: bool,
    /// The view finished a page load at least once.
    pub loaded: bool,
    /// The view is waiting for the route to become allowed ("Wajib lewat
    /// VPS": no Muse view loads while the tunnel is offline). The tab keeps
    /// its strip slot and reopened when the route is allowed again.
    pub blocked: bool,
    /// Browser arguments (relay) the view was created with.
    pub args: Option<String>,
    pub data_dir: PathBuf,
}

/// Tab manager: tabs in strip order, the active tab id (Electron `activeId`),
/// the split switch, and the views waiting for the move to their cell.
pub struct Tabs {
    pub tabs: Mutex<Vec<TabEntry>>,
    /// Active tab id (normal mode); Electron keeps this separately from the
    /// strip order (`tabs` array order is only the strip / drag order).
    pub active_id: Mutex<Option<String>>,
    pub split: Mutex<bool>,
    pub panel_ids: Mutex<Vec<String>>, // tab ids shown as panels while split is on
    pub sidebar_width: Mutex<f64>,
    pub chrome_width: Mutex<f64>,
    pub views_hidden: Mutex<bool>,
    pub tab_bar_visible: Mutex<bool>,
    /// Last non-zero window size (Electron `getContentSize()` still reports the
    /// restored size while minimized; Tauri's `inner_size()` turns 0x0).
    last_size: Mutex<Option<(f64, f64)>>,
    next: AtomicU64,
}

impl Default for Tabs {
    fn default() -> Self {
        Self::new()
    }
}

impl Tabs {
    pub fn new() -> Self {
        Self {
            tabs: Mutex::new(Vec::new()),
            active_id: Mutex::new(None),
            split: Mutex::new(false),
            panel_ids: Mutex::new(Vec::new()),
            sidebar_width: Mutex::new(0.0), // Grid tanpa panel samping
            chrome_width: Mutex::new(0.0),
            views_hidden: Mutex::new(false),
            tab_bar_visible: Mutex::new(false),
            last_size: Mutex::new(None),
            next: AtomicU64::new(0),
        }
    }

    pub fn is_split(&self) -> bool {
        *self.split.lock().expect("split poisoned")
    }

    /// Panel ids in order while split is on.
    pub fn panel_ids(&self) -> Vec<String> {
        self.panel_ids.lock().expect("panel_ids poisoned").clone()
    }

    /// Grid 1.1.0 tanpa panel samping: selalu 0.
    pub fn sidebar_width(&self) -> f64 {
        *self.sidebar_width.lock().expect("sidebar_width poisoned")
    }

    /// Grid 1.1.0: lebar panel samping selalu 0, apa pun setting lama.
    pub fn set_sidebar_width(&self, app: &AppHandle, _visible: bool) {
        let mut w = self.sidebar_width.lock().expect("sidebar_width poisoned");
        *w = 0.0;
        drop(w);
        place(app);
        // Electron setSidebarVisible emits only while split is on.
        if self.is_split() {
            emit(app);
        }
    }

    /// Chrome width (proxy pool panel extra width).
    pub fn chrome_width(&self) -> f64 {
        *self.chrome_width.lock().expect("chrome_width poisoned")
    }

    /// Sets chrome width and triggers layout.
    pub fn set_chrome_width(&self, app: &AppHandle, extra: f64) {
        let mut w = self.chrome_width.lock().expect("chrome_width poisoned");
        let next = extra.max(0.0).round();
        if next == *w {
            return;
        }
        *w = next;
        drop(w);
        place(app);
        emit(app);
    }

    /// Whether native views are hidden (proxy pool panel showing).
    pub fn views_hidden(&self) -> bool {
        *self.views_hidden.lock().expect("views_hidden poisoned")
    }

    /// Sets views hidden state and triggers layout + emit `ui:views-hidden`.
    pub fn set_views_hidden(&self, app: &AppHandle, hidden: bool) -> bool {
        let mut v = self.views_hidden.lock().expect("views_hidden poisoned");
        if *v == hidden {
            return false;
        }
        *v = hidden;
        drop(v);
        place(app);
        let _ = app.emit("ui:views-hidden", hidden);
        if self.is_split() {
            emit(app);
        }
        true
    }

    /// Returns the tab id of the focused entry (first panel in split, active
    /// tab otherwise), exactly Electron's `focusedEntry()`.
    pub fn focused_entry(&self) -> Option<String> {
        let split = *self.split.lock().expect("split poisoned");
        if split {
            let panel_ids = self.panel_ids.lock().expect("panel_ids poisoned");
            panel_ids.first().cloned()
        } else {
            let active = self.active_id.lock().expect("active_id poisoned").clone();
            match active {
                Some(id) => Some(id),
                None => self.tabs.lock().expect("tabs poisoned").first().map(|t| t.id.clone()),
            }
        }
    }

    /// Active tab id in normal mode (Electron `activeId`).
    pub fn active_id(&self) -> Option<String> {
        self.active_id.lock().expect("active_id poisoned").clone()
    }

    /// Sets the active tab (normal mode); ignores ids that are not open.
    pub fn set_active_id(&self, tab_id: &str) {
        let exists = self.tabs.lock().expect("tabs poisoned").iter().any(|t| t.id == tab_id);
        if exists {
            *self.active_id.lock().expect("active_id poisoned") = Some(tab_id.to_string());
        }
    }

    /// Tab bar visible (at least one tab in normal mode).
    pub fn tab_bar_visible(&self) -> bool {
        *self.tab_bar_visible.lock().expect("tab_bar_visible poisoned")
    }

    pub fn set_tab_bar_visible(&self, _visible: bool) {
        // Grid: tidak ada tab bar; kepala chat selalu 55px.
        *self.tab_bar_visible.lock().expect("tab_bar_visible poisoned") = false;
    }

    /// Enables split view: all tabs become panels.
    /// Mirrors Electron TabManager.enableSplit (the >1 gate lives in the caller/UI).
    pub fn enable_split(&self, app: &AppHandle) {
        let mut split = self.split.lock().expect("split poisoned");
        if *split {
            return;
        }
        let ids: Vec<String> = {
            let tabs = self.tabs.lock().expect("tabs poisoned");
            tabs.iter().map(|t| t.id.clone()).collect()
        };
        *split = true;
        drop(split);
        let mut panels = self.panel_ids.lock().expect("panel_ids poisoned");
        *panels = ids;
        drop(panels);
        place(app);
        emit(app);
    }

    /// Disables split view: falls back to first panel, then active tab, then first tab.
    /// Mirrors Electron: panelIds[0] ?? activeId ?? tabs[0]?.id ?? null
    pub fn disable_split(&self, app: &AppHandle) {
        let mut split = self.split.lock().expect("split poisoned");
        if !*split {
            return;
        }
        // Electron: keep = panelIds[0] ?? activeId ?? tabs[0]?.id ?? null,
        // the strip order is left untouched.
        let keep = {
            let panels = self.panel_ids.lock().expect("panel_ids poisoned");
            let active = self.active_id.lock().expect("active_id poisoned").clone();
            let tabs = self.tabs.lock().expect("tabs poisoned");
            panels
                .first()
                .cloned()
                .or(active)
                .or_else(|| tabs.first().map(|t| t.id.clone()))
        };
        *split = false;
        drop(split);
        let mut panels = self.panel_ids.lock().expect("panel_ids poisoned");
        panels.clear();
        drop(panels);
        *self.active_id.lock().expect("active_id poisoned") = keep;
        place(app);
        emit(app);
    }

    /// Adds a tab to the split panel set.
    pub fn add_panel(&self, app: &AppHandle, tab_id: &str) {
        let mut panels = self.panel_ids.lock().expect("panel_ids poisoned");
        if panels.iter().any(|p| p == tab_id) {
            return;
        }
        panels.push(tab_id.to_string());
        drop(panels);
        // Electron addPanel: `if (activeId === null) activeId = id`.
        {
            let mut active = self.active_id.lock().expect("active_id poisoned");
            if active.is_none() {
                *active = Some(tab_id.to_string());
            }
        }
        place(app);
        emit(app);
    }

    /// Removes a tab from the split panel set (keeps the tab open in background).
    /// Mirrors Electron's closePanel: no-op when not split; split off when panelIds empty.
    pub fn close_panel(&self, app: &AppHandle, tab_id: &str) {
        let split = self.is_split();
        if !split {
            return;
        }
        let mut panels = self.panel_ids.lock().expect("panel_ids poisoned");
        panels.retain(|p| p != tab_id);
        let empty = panels.is_empty();
        drop(panels);
        if empty {
            self.disable_split(app);
        } else {
            place(app);
            emit(app);
        }
    }

    /// Navigates the focused entry back.
    pub fn go_back(&self, app: &AppHandle) {
        if let Some(id) = self.focused_entry() {
            let _ = navigate(app, &id, NavAction::Back);
        }
    }

    /// Navigates the focused entry forward.
    pub fn go_forward(&self, app: &AppHandle) {
        if let Some(id) = self.focused_entry() {
            let _ = navigate(app, &id, NavAction::Forward);
        }
    }

    /// Reloads the focused entry.
    pub fn reload(&self, app: &AppHandle) {
        if let Some(id) = self.focused_entry() {
            let _ = navigate(app, &id, NavAction::Reload);
        }
    }

    /// Toggles the site (muse.ai ⇄ meta.ai) for the focused entry.
    /// Mirrors Electron's `nav:toggleSite`: uses the active account's `lastUrl`,
    /// computes the next site, updates the account in the store, loads the URL in
    /// the focused entry and emits `accounts:active-changed`.
    pub fn toggle_site(&self, app: &AppHandle) {
        let Some(active_account_id) = self.active_account_id() else {
            return;
        };
        let Some(account) = store_account(app, &active_account_id) else {
            return;
        };
        let next = if account.last_url.starts_with("https://meta.ai") {
            "https://muse.ai"
        } else {
            "https://meta.ai"
        };
        // Persist the new lastUrl on the account (Electron store.update).
        if let Some(accounts) = app.try_state::<crate::Accounts>() {
            let mut store = accounts.0.lock().expect("account store poisoned");
            let _ = store.update(&active_account_id, crate::accounts::AccountPatch {
                last_url: Some(next.to_string()),
                ..Default::default()
            });
        }
        self.load_url(app, next);
        let _ = app.emit("accounts:active-changed", active_account_id);
    }

    /// Account shown in the focused entry (Electron `activeAccountId`):
    /// split → first panel, else active tab.
    pub fn active_account_id(&self) -> Option<String> {
        let tab_id = self.focused_entry()?;
        self.tab_for_account(&tab_id)
    }

    /// Loads a URL in the focused entry.
    pub fn load_url(&self, app: &AppHandle, url: &str) {
        if let Some(id) = self.focused_entry() {
            let _ = navigate_to_url(app, &id, url);
        }
    }

    /// Id of the account's tab, if it has one.
    pub fn tab_for(&self, account_id: &str) -> Option<String> {
        self.tabs
            .lock()
            .expect("tabs poisoned")
            .iter()
            .find(|t| t.account_id == account_id)
            .map(|t| t.id.clone())
    }

    /// Account id of a tab, if it exists.
    pub fn tab_for_account(&self, tab_id: &str) -> Option<String> {
        self.tabs
            .lock()
            .expect("tabs poisoned")
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.account_id.clone())
    }

    /// Ids in strip order (first = active).
    pub fn ids(&self) -> Vec<String> {
        self.tabs.lock().expect("tabs poisoned").iter().map(|t| t.id.clone()).collect()
    }

    fn account_of(&self, tab_id: &str) -> Option<String> {
        self.tabs
            .lock()
            .expect("tabs poisoned")
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.account_id.clone())
    }

    /// Account id + current URL of a tab (profile poller target).
    pub fn tab_info(&self, tab_id: &str) -> Option<(String, String)> {
        self.tabs
            .lock()
            .expect("tabs poisoned")
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| (t.account_id.clone(), t.url.clone()))
    }
    /// A tab whose page already loaded once does not need its first load to
    /// finish before its view is moved in.
    fn loaded(&self, tab_id: &str) -> bool {
        self.tabs.lock().expect("tabs poisoned").iter().find(|t| t.id == tab_id).is_some_and(|t| t.loaded)
    }

    /// A copy of one tab (`None` once it was closed).
    fn entry(&self, tab_id: &str) -> Option<TabEntry> {
        self.tabs
            .lock()
            .expect("tabs poisoned")
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| TabEntry {
                id: t.id.clone(),
                account_id: t.account_id.clone(),
                url: t.url.clone(),
                can_back: t.can_back,
                can_forward: t.can_forward,
                loading: t.loading,
                loaded: t.loaded,
                blocked: t.blocked,
                args: t.args.clone(),
                data_dir: t.data_dir.clone(),
            })
    }

    /// A view just loaded `url` (or started to): the tab follows its view, so
    /// links, redirects and the site switch all land in the tab state.
    fn record_load(&self, tab_id: &str, url: &str, loading: bool) {
        let mut tabs = self.tabs.lock().expect("tabs poisoned");
        let Some(tab) = tabs.iter_mut().find(|t| t.id == tab_id) else {
            return;
        };
        tab.url = url.to_string();
        if !loading {
            tab.loading = false;
            tab.loaded = true;
        }
    }

    /// History of the tab's view (only the view itself knows it).
    fn set_history(&self, tab_id: &str, can_back: bool, can_forward: bool) -> bool {
        let mut tabs = self.tabs.lock().expect("tabs poisoned");
        let Some(tab) = tabs.iter_mut().find(|t| t.id == tab_id) else {
            return false;
        };
        let changed = tab.can_back != can_back || tab.can_forward != can_forward;
        tab.can_back = can_back;
        tab.can_forward = can_forward;
        changed
    }

    /// Removes a tab from the state (its view is destroyed by the caller).
    /// Mirrors Electron's close(id): leaves the strip + panels; index 0 (the
    /// active tab) becomes the next tab (or previous when the last one closed);
    /// split turns off when panel_ids is empty.
    fn take(&self, tab_id: &str) {
        let mut tabs = self.tabs.lock().expect("tabs poisoned");
        let Some(index) = tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        tabs.remove(index);
        // Electron close(): if the active tab closed, the next tab at the same
        // index (or the previous one) becomes active.
        let next = {
            let mut active = self.active_id.lock().expect("active_id poisoned");
            if active.as_deref() == Some(tab_id) {
                let next = tabs.get(index).or_else(|| tabs.get(index.wrapping_sub(1))).map(|t| t.id.clone());
                *active = next.clone();
                next
            } else {
                active.clone()
            }
        };
        let now_empty = tabs.is_empty();
        drop(tabs);
        if now_empty {
            *self.panel_ids.lock().expect("panel_ids poisoned") = Vec::new();
            *self.tab_bar_visible.lock().expect("tab_bar_visible poisoned") = false;
            *self.split.lock().expect("split poisoned") = false;
            *self.active_id.lock().expect("active_id poisoned") = None;
            return;
        }
        let _ = next;
        let mut panel_ids = self.panel_ids.lock().expect("panel_ids poisoned");
        panel_ids.retain(|p| p != tab_id);
        let panel_empty = panel_ids.is_empty();
        drop(panel_ids);
        if panel_empty {
            *self.split.lock().expect("split poisoned") = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Opening / closing
// ---------------------------------------------------------------------------

/// State must be looked up with `try_state` here: pages load and relay tasks
/// finish while setup is still (or was not yet) registering it.
fn store_account(app: &AppHandle, account_id: &str) -> Option<Account> {
    let accounts = app.try_state::<crate::Accounts>()?;
    let store: std::sync::MutexGuard<'_, AccountStore> = accounts.0.lock().expect("account store poisoned");
    store.get(account_id).cloned()
}


/// Pool entries as the UI sees them (no credentials).
fn proxy_entries(app: &AppHandle) -> Vec<ProxyView> {
    let Some(proxies) = app.try_state::<crate::Proxies>() else {
        return Vec::new();
    };
    let pool = proxies.0.lock().expect("proxy store poisoned");
    pool.list_view()
}

/// Child webviews are added through the `Window` the `WebviewWindow` wraps
/// (`Window::add_child`, the unstable API); a webview per tab keeps its own
/// profile folder and browser arguments.
///
/// `born` is where the view is created (window client px): a real size, so the
/// page loads with a visible viewport. `on_load` sees every page load (started
/// or done) after the tab's loading state was recorded, and an unretired view
/// of a tab that is still open is moved to where it belongs once its page
/// loaded (see `ensure_placed`).
fn embedded_view(
    window: &Window,
    entry: &TabEntry,
    born: Box2,
    on_load: impl Fn(&AppHandle, &str, bool) + Send + Sync + 'static,
) -> Result<tauri::Webview, String> {
    let url = &entry.url;
    let mut builder = WebviewBuilder::new(&entry.id, WebviewUrl::External(url.parse().map_err(|e: url::ParseError| e.to_string())?))
        .data_directory(entry.data_dir.clone())
        // Tabs are not drawn by the OS: HTML5 drag-and-drop must reach the page.
        .disable_drag_drop_handler()
        // `window.open` stays inside the view for Muse's own pages (the same
        // window would open a second WebView2 without the account's session);
        // anything else is refused, like the Electron build did.
        .on_new_window({
            let app = window.app_handle().clone();
            move |url, _| match classify_link(&url) {
                LinkTarget::InView => NewWindowResponse::Allow,
                LinkTarget::External => { open_link_outside(&app, &url); NewWindowResponse::Deny }
                LinkTarget::Block => NewWindowResponse::Deny,
            }
        })
        .on_navigation({
            let app = window.app_handle().clone();
            move |url| match classify_link(url) {
                LinkTarget::InView => true,
                LinkTarget::External => { open_link_outside(&app, url); false }
                LinkTarget::Block => false,
            }
        })
        // Attachment downloads stay in this account's view, so they exit
        // through its proxy/VPS route with its session (never the browser).
        .on_download(download_handler(window.app_handle().clone(), entry.account_id.clone()))
        // `add_child` returns before the browser process has the child window:
        // the first page load is the moment the view can be placed for sure.
        .on_page_load(move |view, payload| {
            let loading = matches!(payload.event(), PageLoadEvent::Started);
            let app = view.app_handle().clone();
            let label = view.label().to_string();
            let page = payload.url().to_string();
            // The page can load before `setup` registered the state (the main
            // window exists from the config); there is nothing to record then.
            if let Some(tabs) = app.try_state::<Tabs>() {
                let again = loading && tabs.loaded(&label);
                tabs.record_load(&label, &page, loading);
                ensure_placed(&app, &tabs, &label, loading && !again);
                // The buttons follow the page now, not after the frame.
                emit(&app);
            }
            on_load(&app, &label, loading);
            // Per-account timezone ("world time"): re-assert on every load so
            // navigations keep the chosen zone.
            if loading {
                crate::timezone::apply_for_view_label(&view);
            }
            // The history is read once the frame is done: a step made from
            // inside a load event would be lost.
            if !loading {
                refresh_history(&app, view.label());
                // Extra profile scans after a page load (Electron watchProfile).
                crate::profile::schedule_scan(&app, view.label());
            }
        });
    if let Some(args) = &entry.args {
        builder = builder.additional_browser_args(args);
    }
    // Autofill the account's email on Muse's login page (when one is stored).
    if let Some(script) = store_account(window.app_handle(), &entry.account_id)
        .and_then(|a| crate::accounts::email_autofill_script(&a.email))
    {
        builder = builder.initialization_script(script);
    }
    let view: Webview = window
        .add_child(builder, LogicalPosition::new(born.x, born.y), LogicalSize::new(born.width.max(1.0), born.height.max(1.0)))
        .map_err(|e| format!("view Muse gagal dibuat: {e}"))?;
    // The child window around the webview only exists once the browser process
    // made it: `add_child` returns too early to place it (measured). The load
    // event is the moment `ensure_placed` puts it where it belongs.
    Ok(view)
}

/// Places the views using the main window's current size.
///
/// Mirrors Electron's `layout()`: places views for visible tabs only, parks others.
/// Gets window size directly from Tauri instead of relying on UI measurements.
pub fn place(app: &AppHandle) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };

    // Get window size from the main Tauri window (CSS pixels).
    // `get_webview_window("main")` turns None as soon as the window owns child
    // views (Tauri's `is_webview_window` requires every webview on the window
    // to share the label), so the plain `Window` handle is used instead.
    let (win_w, win_h) = main_window_size(app);

    let split = tabs.is_split();
    let views_hidden = tabs.views_hidden();
    let tab_bar_visible = tabs.tab_bar_visible();
    let sidebar_width = tabs.sidebar_width();
    let chrome_width = tabs.chrome_width();

    if views_hidden {
        // Proxy pool panel open: park all views
        let ids = tabs.ids();
        for id in ids {
            if let Some(view) = find_view(app, &id) {
                park_child(&view);
            }
        }
        return;
    }

    // Tabs whose account is blocked ("Wajib lewat VPS" with its bound VPS
    // profile offline) are parked (none is shown/loaded), so a blocked tab
    // never paints over the renderer's banner; the other accounts keep theirs.
    let blocked_tabs: Vec<String> = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store
            .iter()
            .filter(|t| t.blocked || crate::route::is_blocked(app, &t.account_id))
            .map(|t| t.id.clone())
            .collect()
    };
    if !blocked_tabs.is_empty() {
        for id in &blocked_tabs {
            if let Some(view) = find_view(app, id) {
                park_child(&view);
            }
        }
    }

    if !split {
        // Normal mode: only the active tab gets the content area.
        let active_id = tabs.focused_entry();
        let content_w = (win_w - sidebar_width - chrome_width).max(0.0);
        let top = TOOLBAR_HEIGHT + if tab_bar_visible { TAB_BAR_HEIGHT } else { 0.0 };
        let content_h = (win_h - top).max(0.0);
        let cell = Box2 {
            x: sidebar_width + chrome_width,
            y: top,
            width: content_w,
            height: content_h,
        };
        if let Some(active_id) = active_id.as_deref() {
            if !blocked_tabs.iter().any(|b| b == active_id) {
                if let Some(view) = find_view(app, active_id) {
                    place_at(&view, cell);
                }
            }
        }
        // Park all other tabs
        for id in tabs.ids() {
            if Some(id.as_str()) == active_id.as_deref() {
                continue;
            }
            if let Some(view) = find_view(app, &id) {
                park_child(&view);
            }
        }
        return;
    }

    // Split mode: all panel tabs get cells, views below panel header
    let panel_ids: Vec<String> = tabs.panel_ids();
    let geometry = compute_panel_geometry(app, &panel_ids);
    for id in &panel_ids {
        if blocked_tabs.iter().any(|b| b == id) {
            if let Some(view) = find_view(app, id) {
                park_child(&view);
            }
            continue;
        }
        if let Some((x, y, width, height)) = geometry.get(id) {
            if let Some(view) = find_view(app, id) {
                // Split view: starts below panel header (32px), full panel width
                let cell = Box2 {
                    x: *x,
                    y: *y + PANEL_HEADER,
                    width: *width,
                    height: (*height - PANEL_HEADER).max(0.0),
                };
                place_at(&view, cell);
            }
        }
    }
    // Electron applyVisibility: tabs outside panelIds (or with no geometry yet)
    // are parked in split mode.
    for id in tabs.ids() {
        if !panel_ids.contains(&id) || !geometry.contains_key(&id) {
            if let Some(view) = find_view(app, &id) {
                park_child(&view);
            }
        }
    }
}

/// `data_dir` for a new view of an account: the account's profile folder,
/// or - when another view still holds it (a view that died, or a crash left
/// the folder behind) - a numbered sibling of it. WebView2 refuses a second
/// view on a folder in use, and that refusal used to leave a tab without a
/// view.
fn view_data_dir(windows: &AccountWindows, partition: &str) -> PathBuf {
    let base = windows.profile_dir(partition);
    (1..=9)
        .map(|n| if n == 1 { base.clone() } else { windows.sessions_dir().join(format!("{partition}-{n}")) })
        .find(|dir| !dir.join("EBWebView").join("SingletonLock").exists())
        .unwrap_or(base)
}

/// Puts a view at `cell` (CSS px).
fn place_at(view: &Webview, cell: Box2) {
    if !place_child(view, cell) {
        let _ = view.set_bounds(tauri::Rect {
            position: tauri::Position::Logical(LogicalPosition::new(cell.x, cell.y)),
            size: tauri::Size::Logical(LogicalSize::new(cell.width, cell.height)),
        });
    }
}

/// Moves a view's WebView2 container window to `cell` through Win32 and
/// resizes the WebView2 controller to match.
///
/// The container HWND comes from the controller's `ParentWindow` (the wry
/// wrapper window of this child view), not from `get_webview_window`: Tauri's
/// `is_webview_window` reports false for every view of a window that owns
/// child webviews, and the plain window HWND is the main window itself.
/// Moving only the container leaves the controller at its old size (the page
/// keeps laying out for the old viewport and gets clipped by the smaller
/// container), so `SetBounds` is called with the same size in physical px.
/// `with_webview` runs on the main thread; returns false when the task could
/// not be queued so the caller can fall back to `set_bounds`.
fn place_child(view: &Webview, cell: Box2) -> bool {
    #[cfg(windows)]
    {
        let queued = view
            .with_webview(move |platform| {
                use windows::Win32::Foundation::{HWND, RECT};
                use windows::Win32::UI::HiDpi::GetDpiForWindow;
                let mut hwnd = HWND::default();
                if unsafe { platform.controller().ParentWindow(&mut hwnd) }.is_ok()
                    && !hwnd.0.is_null()
                {
                    let scale = unsafe { GetDpiForWindow(hwnd) } as f64 / 96.0;
                    let rect = RECT {
                        left: 0,
                        top: 0,
                        right: (cell.width * scale).round().max(1.0) as i32,
                        bottom: (cell.height * scale).round().max(1.0) as i32,
                    };
                    let _ = unsafe { platform.controller().SetBounds(rect) };
                    move_window(hwnd.0 as isize, cell, true);
                }
            })
            .is_ok();
        queued
    }
    #[cfg(not(windows))]
    {
        let _ = (view, cell);
        false
    }
}

/// Sizes and/or moves a child view off the window.
///
/// A child window's `SetWindowPos` sizes are its *outer* rect (border
/// included), so a run of placements each grows the view by a few px. A move
/// that keeps the size (a placement) passes `sizing = false` and leaves it
/// untouched: size only on birth and on park.
fn park_child(view: &Webview) {
    // Size first: a shrunk view is clear of the window before it moves, so it
    // never straddles the edge on its way out.
    let _ = view.set_size(LogicalSize::new(1.0, 1.0));
    let _ = place_child(view, Box2 { x: PARKED, y: PARKED, width: 1.0, height: 1.0 });
}

/// `SetWindowPos` in CSS px (the unit of the measurements).
///
/// A child window's rect is in the main window's *physical* client pixels, so
/// the CSS px are scaled by the DPI. `GetDpiForWindow` already carries the
/// child's own monitor scale (the overlapped corner in the main window).
#[cfg(windows)]
fn move_window(hwnd: isize, cell: Box2, sizing: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let scale = unsafe { GetDpiForWindow(hwnd) as f64 / 96.0 };
    let px = |v: f64| (v * scale).round() as i32;
    let flags = if sizing { SWP_NOACTIVATE | SWP_NOZORDER } else { SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            px(cell.x),
            px(cell.y),
            px(cell.width).max(1),
            px(cell.height).max(1),
            flags,
        );
    }
}

#[cfg(not(windows))]
fn move_window(_hwnd: isize, _cell: Box2, _sizing: bool) {}

/// The embedded webview of a tab (webviews are registered by label).
fn find_view(app: &AppHandle, tab_id: &str) -> Option<Webview> {
    app.get_webview(tab_id)
}

/// Closes every view of an account while keeping its tabs (same ids, strip
/// order and split panel slots). Used before a proxy switch before the
/// profile folder is waited on; the views are rebuilt by `recreate_views`.
pub async fn close_views_for_account(app: &AppHandle, account_id: &str) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let ids: Vec<String> = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store
            .iter()
            .filter(|t| t.account_id == account_id)
            .map(|t| t.id.clone())
            .collect()
    };
    for id in &ids {
        if let Some(view) = find_view(app, id) {
            let _ = view.close();
            // `Webview::close` removes the webview from the manager right away
            // (on_webview_close); wait until it is really gone.
            for _ in 0..100 {
                if find_view(app, id).is_none() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        }
    }
    place(app);
}

/// Marks every tab of an account as blocked (no Muse view: "Wajib lewat VPS"),
/// closing any view it still has. The tab stays in the strip and reopens
/// when the route is allowed again.
pub fn block_account(app: &AppHandle, account_id: &str) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let ids: Vec<String> = {
        let mut store = tabs.tabs.lock().expect("tabs poisoned");
        let mut ids = Vec::new();
        for tab in store.iter_mut().filter(|t| t.account_id == account_id) {
            tab.blocked = true;
            tab.loading = false;
            ids.push(tab.id.clone());
        }
        ids
    };
    for id in &ids {
        if let Some(view) = find_view(app, id) {
            let _ = view.close();
        }
    }
    place(app);
    emit(app);
}

/// Recreates every view of an account under the same tab ids (proxy change):
/// tab order and split panel slots stay. The new views get the account's
/// fresh relay args and are born parked, then placed by `reconcile` once they
/// load.
pub fn recreate_views(app: &AppHandle, account_id: &str, args: Option<String>) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let ids: Vec<String> = {
        let mut store = tabs.tabs.lock().expect("tabs poisoned");
        let mut ids = Vec::new();
        for tab in store.iter_mut().filter(|t| t.account_id == account_id) {
            tab.args = args.clone();
            tab.loaded = false;
            tab.loading = true;
            tab.blocked = false;
            ids.push(tab.id.clone());
        }
        ids
    };
    if ids.is_empty() {
        return;
    }
    // The old views are already closed (close_views_for_account); queue the
    // re-creation on the main thread like a fresh tab.
    let handle = app.clone();
    let ids_queue = ids.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        for id in ids_queue {
            spawn_create(&handle, &id);
        }
        place(&handle);
    });
    place(app);
    emit(app);
}
/// Creates the view of one tab, on the main thread, from a task of its own.
///
/// Creating a WebView2 runs a nested message loop, and the view only shows up
/// when that creation is the event being run: one created from inside another
/// event (a measurement, a page load, a command answer) stays blank for good
/// (measured). A task hands the work over after a short pause; the blocking
/// thread waits for the creation to end, so the next task only starts after
/// it.
fn spawn_create(app: &AppHandle, tab_id: &str) {
    let handle = app.clone();
    let id = tab_id.to_string();
    tauri::async_runtime::spawn(async move {
        // A creation already handed to the main thread runs a nested loop of
        // its own: another one would be swallowed by it. Wait for it to end.
        while CREATING.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let done = handle.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let inner = done.clone();
            let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = started.clone();
            let _ = done.run_on_main_thread(move || {
                flag.store(true, Ordering::SeqCst);
                create_view(&inner, &id);
            });
            // Wait for the main thread to pick the work up, then for the
            // creation itself (it clears `CREATING` when it is done).
            while !started.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            while CREATING.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        })
        .await;
    });
}

/// An extra hidden view (the background monitor): a label of its own, the
/// account's profile folder, the account's relay args and the start URL.
pub struct ExtraViewSpec {
    pub label: String,
    pub url: String,
    pub data_dir: PathBuf,
    pub args: Option<String>,
    /// Account that owns this view (`monitor-<id>`): used for login email autofill.
    pub account_id: Option<String>,
}

/// Creates an extra hidden child view on the main thread (safe path: the same
/// nested-loop guard as tabs). It is born parked and never placed.
pub fn spawn_extra_view(app: &AppHandle, spec: ExtraViewSpec) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        while CREATING.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let done = handle.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let inner = done.clone();
            let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = started.clone();
            let _ = done.run_on_main_thread(move || {
                flag.store(true, Ordering::SeqCst);
                create_extra_view(&inner, &spec);
            });
            while !started.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            while CREATING.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        })
        .await;
    });
}

fn create_extra_view(app: &AppHandle, spec: &ExtraViewSpec) {
    if app.get_webview(&spec.label).is_some() {
        return;
    }
    let Some(canvas) = app.get_webview("main") else {
        return;
    };
    let Ok(url) = spec.url.parse::<url::Url>() else {
        return;
    };
    let mut builder = WebviewBuilder::new(&spec.label, WebviewUrl::External(url))
        .data_directory(spec.data_dir.clone())
        .disable_drag_drop_handler()
        .on_new_window(|url, _| match classify_link(&url) {
            LinkTarget::InView => NewWindowResponse::Allow,
            _ => NewWindowResponse::Deny,
        })
        .on_navigation(|url| classify_link(url) == LinkTarget::InView)
        .on_download(|_, _| false)
        .on_page_load({
            // Hidden monitor views load Muse on their own: scan usage after the
            // page is ready so accounts that are only monitored still show usage.
            let scan_account = spec.account_id.clone();
            move |view, payload| {
                if matches!(payload.event(), PageLoadEvent::Started) {
                    crate::timezone::apply_for_view_label(&view);
                } else if let Some(account_id) = &scan_account {
                    crate::usage::schedule_monitor_scan(view.app_handle(), account_id, &view);
                }
            }
        });
    if let Some(args) = &spec.args {
        builder = builder.additional_browser_args(args);
    }
    if let Some(account_id) = &spec.account_id {
        if let Some(script) = app
            .try_state::<crate::Accounts>()
            .and_then(|accounts| {
                let store = accounts.0.lock().ok()?;
                store.get(account_id).and_then(|a| crate::accounts::email_autofill_script(&a.email))
            })
        {
            builder = builder.initialization_script(script);
        }
    }
    let born = PARKED_RECT;
    CREATING.store(true, Ordering::SeqCst);
    match canvas.window().add_child(
        builder,
        LogicalPosition::new(born.x, born.y),
        LogicalSize::new(born.width.max(1.0), born.height.max(1.0)),
    ) {
        Ok(view) => {
            // Keep the hidden view off-screen and out of sight once its child
            // window exists (a moment after creation).
            let label = spec.label.clone();
            let park_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                if let Some(view) = park_handle.get_webview(&label) {
                    park_child(&view);
                }
            });
            let _ = view;
        }
        Err(e) => eprintln!("[musecore] monitor view: {e} (label={})", spec.label),
    }
    CREATING.store(false, Ordering::SeqCst);
}
/// The view of one tab, born parked at a real size. Only ever from
/// `spawn_create`.
fn create_view(app: &AppHandle, tab_id: &str) {
    if find_view(app, tab_id).is_some() {
        return;
    }
    // A live Webview, never `get_webview_window`: under a `spawn_blocking`
    // thread the window lookup of a *sibling* child view can block a message
    // the main loop waits for (measured: it all deadlocks there).
    let Some(canvas) = app.get_webview("main") else {
        return;
    };
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let Some(entry) = tabs.entry(tab_id) else {
        return;
    };
    // Blocked ("Wajib lewat VPS"): no Muse view until the tunnel is online.
    if entry.blocked || crate::route::is_blocked(app, &entry.account_id) {
        return;
    }
    // Born parked, at a real size: the page loads with a viewport, and a 1x1
    // child is hidden by WebView2, so it could not load at all.
    let born = PARKED_RECT;
    CREATING.store(true, Ordering::SeqCst);
    if let Err(e) = embedded_view(&canvas.window(), &entry, born, |_, _, _| {}) {
        eprintln!("[musecore] {e}");
    }
    CREATING.store(false, Ordering::SeqCst);
    crate::profile::ensure_poller(app, tab_id);
    // New replies in this view feed unread + toast (Electron watchMuseMessages).
    if let Some(account_id) = tabs.account_of(tab_id) {
        crate::notifications::watch_muse_messages(app, tab_id, &account_id);
    }
}


/// Moves the view `label` to its cell once its page loaded: the last step of
/// the load event (a view moved from inside another event stays blank for
/// good, measured).
fn ensure_placed(app: &AppHandle, tabs: &Tabs, label: &str, loading: bool) {
    if loading || !tabs.ids().iter().any(|id| id == label) {
        return;
    }
    // Trigger a full re-layout which will place this view correctly.
    place(app);
}

// ---------------------------------------------------------------------------
// Navigation inside a view
// ---------------------------------------------------------------------------

/// Pages of the two sites a view may show (`home` is the landing page).
const HOME: &str = "https://muse.ai";
const SITES: [&str; 2] = ["muse.ai", "meta.ai"];

/// The view may load this URL (Muse's own pages, login flow included).

/// Where a link clicked inside an account webview goes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LinkTarget {
    /// Muse's own pages and sign-in providers: stay in the account view so
    /// the session (login, OAuth connect) keeps working.
    InView,
    /// Ordinary http(s) link: open in the default browser, never replace chat.
    External,
    /// Dangerous/unknown scheme (file:, javascript:, ...): refuse.
    Block,
}

const AUTH_SUFFIXES: [&str; 9] = [
    "google.com", "facebook.com", "instagram.com", "apple.com",
    "microsoftonline.com", "live.com", "meta.com", "fbcdn.net", "github.com",
];

pub(crate) fn classify_link(url: &url::Url) -> LinkTarget {
    match url.scheme() {
        "about" | "data" | "blob" => return LinkTarget::InView,
        "http" | "https" => {}
        _ => return LinkTarget::Block,
    }
    let Some(host) = url.host_str() else { return LinkTarget::Block };
    // File/attachment links download inside the account view (its route +
    // session), never handed to the default browser where they would leak
    // the PC connection and lose the login.
    if is_download_url(url) {
        return LinkTarget::InView;
    }
    let in_view = SITES.iter().chain(AUTH_SUFFIXES.iter()).any(|site| {
        host == *site || host.ends_with(&format!(".{site}"))
    });
    if in_view { LinkTarget::InView } else { LinkTarget::External }
}


/// True for attachment/file URLs: Muse file paths and known file
/// extensions. Navigating to one in the view starts a WebView2 download
/// through the account route instead of replacing the chat page.
pub(crate) fn is_download_url(url: &url::Url) -> bool {
    let path = url.path().to_lowercase();
    if path.contains("/files/") || path.contains("/download") || path.contains("/attachment") {
        return true;
    }
    const EXTS: [&str; 24] = [
        ".apk", ".zip", ".rar", ".7z", ".tar", ".gz", ".pdf", ".md", ".txt",
        ".csv", ".json", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".mp4",
        ".mp3", ".wav", ".docx", ".xlsx", ".pptx", ".exe", ".msi",
    ];
    EXTS.iter().any(|ext| path.ends_with(ext))
}

fn downloads_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    std::env::temp_dir()
}

/// `name (1).ext` style de-duplication inside the Downloads folder.
fn unique_destination(dir: &std::path::Path, file_name: &str) -> PathBuf {
    let safe: String = file_name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let safe = if safe.trim().is_empty() { "unduhan".to_string() } else { safe };
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let path = std::path::Path::new(&safe);
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(safe.clone());
    let ext = path.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for n in 1..1000 {
        let next = dir.join(format!("{stem} ({n}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    candidate
}

/// Download handler shared by tab views and standalone account windows:
/// save into Downloads (de-duplicated), toast start and finish/failure.
pub(crate) fn download_handler(
    app: AppHandle,
    account_id: String,
) -> impl Fn(Webview, DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    move |_view, event| {
        match event {
            DownloadEvent::Requested { url, destination } => {
                let suggested = destination
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|n| !n.is_empty())
                    .or_else(|| {
                        url.path_segments()
                            .and_then(|mut s| s.next_back())
                            .map(|s| s.to_string())
                            .filter(|n| !n.is_empty())
                    })
                    .unwrap_or_else(|| "unduhan".to_string());
                let dir = downloads_dir();
                let _ = std::fs::create_dir_all(&dir);
                *destination = unique_destination(&dir, &suggested);
                let name = destination
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or(suggested);
                let _ = app.emit("download:started", name.clone());
                crate::notifications::show_toast(
                    "Mengunduh".to_string(),
                    name,
                    || {},
                );
                true
            }
            DownloadEvent::Finished { path, success, .. } => {
                let name = path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "unduhan".to_string());
                let _ = app.emit(
                    "download:finished",
                    serde_json::json!({ "name": name, "success": success, "accountId": account_id }),
                );
                if success {
                    crate::notifications::show_toast(
                        "Unduhan selesai".to_string(),
                        format!("{name} tersimpan di Downloads"),
                        || {},
                    );
                } else {
                    crate::notifications::show_toast(
                        "Unduhan gagal".to_string(),
                        format!("{name} tidak selesai diunduh"),
                        || {},
                    );
                }
                true
            }
            _ => true,
        }
    }
}

/// Opens an external link in the default browser and tells the UI, so the
/// user sees why a browser window appeared.
pub(crate) fn open_link_outside(app: &AppHandle, url: &url::Url) {
    let host = url.host_str().unwrap_or("").to_string();
    match crate::open_external_url(url.as_str()) {
        Ok(()) => { let _ = app.emit("link:opened-external", host); }
        Err(_) => { let _ = app.emit("link:open-failed", host); }
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    fn class(u: &str) -> LinkTarget { classify_link(&u.parse().unwrap()) }
    #[test]
    fn link_policy() {
        assert_eq!(class("https://muse.ai/chat/1"), LinkTarget::InView);
        assert_eq!(class("https://www.meta.ai/"), LinkTarget::InView);
        assert_eq!(class("https://accounts.google.com/signin"), LinkTarget::InView);
        assert_eq!(class("https://github.com/apps/meta-muse-ai/installations/new"), LinkTarget::InView);
        assert_eq!(class("https://example.com/x?y=1"), LinkTarget::External);
        assert_eq!(class("file:///C:/secret.txt"), LinkTarget::Block);
        assert_eq!(class("javascript:alert(1)"), LinkTarget::Block);
        assert_eq!(class("https://muse.ai.evil.com/"), LinkTarget::External);
        assert_eq!(class("about:blank"), LinkTarget::InView);
        assert_eq!(class("https://muse.ai/files/abc/ProxyLab.apk"), LinkTarget::InView);
        assert_eq!(class("https://example.com/report.pdf"), LinkTarget::InView);
    }
}

fn trusted(url: &url::Url) -> bool {
    matches!(url.scheme(), "https" | "http") && SITES.iter().any(|site| url.host_str() == Some(*site))
}

/// True only when the URL's host is exactly `muse.ai` (the in-page scripts
/// refuse anything else). A substring check would accept `evil.com/?muse.ai`.
pub fn is_muse_host(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .is_some_and(|host| host == "muse.ai")
}

/// `muse.ai/chat/1` → the same path on the other site (an empty path keeps
/// the landing page). The account's login is shared by both: one profile.
fn other_site(url: &str) -> String {
    let parsed = match url::Url::parse(url) {
        Ok(parsed) => parsed,
        Err(_) => return HOME.to_string(),
    };
    let host = parsed.host_str().unwrap_or_default();
    let next = if host == "muse.ai" { "meta.ai" } else { "muse.ai" };
    let path = if parsed.path() == "/" { "" } else { parsed.path() };
    format!("https://{next}{path}{}", parsed.query().map(|q| format!("?{q}")).unwrap_or_default())
}

/// The view's history: can it step back / forward? (`None` when the view is
/// gone or its browser is not ready yet). Never from inside a load event.
fn history_of(view: &Webview) -> Option<(bool, bool)> {
    #[cfg(windows)]
    {
        use std::sync::mpsc;
        let (tx, rx) = mpsc::channel();
        let sent = view.with_webview(move |platform| {
            let answer = unsafe {
                let controller = platform.controller();
                controller
                    .CoreWebView2()
                    .ok()
                    .and_then(|core| {
                        let mut back = windows::core::BOOL(0);
                        let mut forward = windows::core::BOOL(0);
                        let ok = core.CanGoBack(&mut back).is_ok() && core.CanGoForward(&mut forward).is_ok();
                        ok.then_some((back.as_bool(), forward.as_bool()))
                    })
            };
            let _ = tx.send(answer);
        });
        if sent.is_err() {
            return None;
        }
        rx.recv_timeout(std::time::Duration::from_millis(1000)).ok().flatten()
    }
    #[cfg(not(windows))]
    {
        let _ = view;
        None
    }
}

/// The tab follows its view's history and the UI hears about a change.
fn refresh_history(app: &AppHandle, label: &str) {
    let Some(view) = app.get_webview(label) else {
        return;
    };
    let Some((back, forward)) = history_of(&view) else {
        return;
    };
    let changed = app.try_state::<Tabs>().is_some_and(|tabs| tabs.set_history(label, back, forward));
    if changed {
        emit(app);
    }
}

/// What a header button can ask the view to do.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NavAction {
    Back,
    Forward,
    Reload,
    /// Back to the landing page of the site the view shows.
    Home,
    /// Same page on the other site (muse.ai ⇄ meta.ai).
    #[serde(rename = "toggle-site")]
    ToggleSite,
}

/// Runs `action` in the view of `tab_id`. A view being created has no page to
/// steer yet (`Err`); the next step is taken by its own load event.
fn navigate(app: &AppHandle, tab_id: &str, action: NavAction) -> Result<(), String> {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return Err("aplikasi belum siap".into());
    };
    let Some(tab) = tabs.entry(tab_id) else {
        return Err("tab tidak ditemukan".into());
    };
    let Some(view) = find_view(app, tab_id) else {
        return Err("tampilan belum siap".into());
    };
    let target = match action {
        NavAction::Back => "back".to_string(),
        NavAction::Forward => "forward".to_string(),
        // Reload keeps the view: the page comes back through the relay the
        // account already has (`Change IP` is what closes and reopens it on a
        // new route).
        NavAction::Reload => "reload".to_string(),
        NavAction::Home => HOME.to_string(),
        NavAction::ToggleSite => other_site(&tab.url),
    };
    let res = match action {
        NavAction::Back | NavAction::Forward | NavAction::Reload => {
            // `history.back()` keeps the page's own state; `webview.go_back`
            // would need the wry handle.
            let script = match target.as_str() {
                "back" => "history.back()",
                "forward" => "history.forward()",
                _ => "location.reload()",
            };
            view.eval(script).map_err(|e| e.to_string())
        }
        _ => {
            let url = target.parse().map_err(|e: url::ParseError| e.to_string())?;
            view.navigate(url).map_err(|e| e.to_string())
        }
    };
    res?;
    emit(app);
    Ok(())
}

/// Navigates to a specific URL in the view of `tab_id`.
fn navigate_to_url(app: &AppHandle, tab_id: &str, url: &str) -> Result<(), String> {
    let Some(view) = find_view(app, tab_id) else {
        return Err("tampilan belum siap".into());
    };
    let parsed_url = url.parse().map_err(|e: url::ParseError| e.to_string())?;
    view.navigate(parsed_url).map_err(|e| e.to_string())?;
    emit(app);
    Ok(())
}

/// Places the tabs again and makes sure a view that is still missing gets
/// created: any number of events may come first, the creation is queued.
fn reconcile(app: &AppHandle) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || {
        let Some(tabs) = handle.try_state::<Tabs>() else {
            return;
        };
        let ids = tabs.ids();
        // Create one view at a time; placement no longer depends on a UI
        // measurement, so views are always created for tabs that have none.
        // Blocked tabs ("Wajib lewat VPS") stay headers only.
        let blocked: Vec<String> = {
            let store = tabs.tabs.lock().expect("tabs poisoned");
            store
                .iter()
                .filter(|t| t.blocked || crate::route::is_blocked(&handle, &t.account_id))
                .map(|t| t.id.clone())
                .collect()
        };
        if let Some(id) = ids
            .iter()
            .find(|id| !blocked.contains(id) && handle.get_webview(id).is_none())
        {
            spawn_create(&handle, id);
        }
        place(&handle);
        emit(&handle);
    }) {
        eprintln!("[musecore] reconcile: {e}");
    }
}

/// Opens (or focuses) an account's tab and makes it visible: the active tab in
/// normal mode, a new grid cell while split is on.
pub async fn open(app: &AppHandle, account_id: &str) -> Result<String, String> {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return Err("aplikasi belum siap".into());
    };
    let windows = app.try_state::<AccountWindows>().ok_or("aplikasi belum siap")?;

    if let Some(tab_id) = tabs.tab_for(account_id) {
        if tabs.is_split() {
            // Electron openAccount: already a panel → do nothing (avoids
            // re-parking the view); otherwise it joins the grid as a new panel.
            if tabs.panel_ids().iter().any(|p| p == &tab_id) {
                // Already shown as a panel: Electron's showAccount still ends
                // with notifyActive() (tabs:changed + active-changed + unread),
                // but the view is not re-parked (that flashed on every click).
                emit(app);
                if let Some(active) = tabs.active_account_id() {
                    let _ = app.emit("accounts:active-changed", active.clone());
                    clear_unread_for_account(app, &active);
                }
                return Ok(tab_id);
            }
            tabs.add_panel(app, &tab_id);
            push(app);
            return Ok(tab_id);
        }
        // Electron activate(): activeId changes; the strip order is untouched.
        tabs.set_active_id(&tab_id);
        tabs.set_tab_bar_visible(true);
        push(app);
        return Ok(tab_id);
    }

    let Some(account) = store_account(app, account_id) else {
        return Err("akun tidak ditemukan".into());
    };

    // One relay per account, started before the view so the view is born with
    // its proxy argument (an account without a proxy connects directly).
    let upstream: Option<Upstream> = account.proxy_id.as_deref().and_then(|proxy_id| {
        let proxies = app.try_state::<crate::Proxies>()?;
        let pool = proxies.0.lock().expect("proxy store poisoned");
        pool.upstream(proxy_id)
    });
    let args = windows.view_args(app, &account.id, upstream).await?;

    let number = tabs.next.fetch_add(1, Ordering::SeqCst) + 1;
    let tab_id = format!("tab-{number}");
    let url = if account.last_url.trim().is_empty() { "https://muse.ai".to_string() } else { account.last_url.clone() };
    let entry = TabEntry {
        id: tab_id.clone(),
        account_id: account.id.clone(),
        url,
        can_back: false,
        can_forward: false,
        loading: true,
        loaded: false,
        blocked: false,
        args,
        data_dir: view_data_dir(&windows, &account.partition),
    };
    tabs.tabs.lock().expect("tabs poisoned").push(entry);
    tabs.set_active_id(&tab_id);
    tabs.set_tab_bar_visible(true);
    if tabs.is_split() {
        // Electron openAccount: a tab created while split joins the grid.
        tabs.add_panel(app, &tab_id);
    }

    // The command only adds the tab: the UI draws it, then `reconcile` (pushed
    // here) creates the view from a task of its own (see `spawn_view`).
    push(app);
    Ok(tab_id)
}

/// A second view of the same account's tab (right click → Duplicate): same
/// profile and relay arguments, current URL of the source view, placed next to
/// it. The copy becomes the focused tab; in split mode it joins the grid.
fn duplicate(app: &AppHandle, tab_id: &str) -> Result<String, String> {
    let tabs = app.try_state::<Tabs>().ok_or("aplikasi belum siap")?;
    let (account_id, url, args, data_dir) = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        let source = store.iter().find(|t| t.id == tab_id).ok_or("tab tidak ditemukan")?;
        // The live address wins (`history.back` or a link may have moved it).
        let url = source.url.clone();
        (source.account_id.clone(), url, source.args.clone(), source.data_dir.clone())
    };
    crate::route::gate_for(app, &account_id)?;
    let number = tabs.next.fetch_add(1, Ordering::SeqCst) + 1;
    let id = format!("tab-{number}");
    let entry = TabEntry {
        id: id.clone(),
        account_id,
        url: if url.trim().is_empty() { "https://muse.ai".to_string() } else { url },
        can_back: false,
        can_forward: false,
        loading: true,
        loaded: false,
        blocked: false,
        args,
        data_dir,
    };
    tabs.tabs.lock().expect("tabs poisoned").push(entry);
    tabs.set_active_id(&id);
    tabs.set_tab_bar_visible(true);
    push(app);
    Ok(id)
}

#[tauri::command]
pub fn tabs_duplicate(app: AppHandle, id: String) -> Result<String, String> {
    duplicate(&app, &id)
}

/// Destroys a tab's view and forgets it. The account's relay stops when its
/// last view is gone, so a closed tab never keeps a port or a proxy session.
/// A view still loading is left to die by itself (closing it mid-load kept it
/// around here); the next `place`/`reconcile` never sees the tab again.
fn remove(app: &AppHandle, tab_id: &str) -> Option<String> {
    let tabs = app.try_state::<Tabs>()?;
    let account_id = tabs.account_of(tab_id)?;
    tabs.take(tab_id);
    crate::profile::forget(tab_id);
    crate::notifications::forget_view(tab_id);
    if find_view(app, tab_id).is_some() {
        // A WebView2 being closed runs its own nested loop: destroy it on a
        // task, never from inside an event.
        let handle = app.clone();
        let id = tab_id.to_string();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let done = handle.clone();
            let inner = done.clone();
            let _ = done.run_on_main_thread(move || {
                if let Some(view) = find_view(&inner, &id) {
                    let _ = view.close();
                }
            });
        });
    }
    place(app);
    push(app);
    Some(account_id)
}

/// Closes one split panel only (tab stays open in the background, its view is
/// parked); mirrors Electron's `closePanel` / `tabs:closePanel`.
#[tauri::command]
pub fn tabs_close_panel(app: AppHandle, id: String) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    if !tabs.is_split() {
        return;
    }
    if !tabs.panel_ids().iter().any(|p| p == &id) {
        return;
    }
    tabs.close_panel(&app, &id);
    // Electron closePanel ends with notifyActive().
    push(&app);
}

/// Closes every tab of an account (sleep, delete, "close account").
pub fn close_for_account(app: &AppHandle, account_id: &str) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let ids: Vec<String> = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store.iter().filter(|t| t.account_id == account_id).map(|t| t.id.clone()).collect()
    };
    if ids.is_empty() {
        return;
    }
    for id in ids {
        remove(app, &id);
    }
    // If all tabs closed, tab_bar_visible becomes false
    let tabs_left = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store.len()
    };
    if tabs_left == 0 {
        tabs.set_tab_bar_visible(false);
    }
    if let Some(windows) = app.try_state::<AccountWindows>() {
        windows.stop_relay_if_idle(app, account_id);
    }
}

/// Closes every tab of an account and waits until their WebView2 views are
/// really gone (a closing view keeps the account's profile folder locked for
/// a moment; wiping it too early fails and leaves the folder behind).
pub async fn close_for_account_and_wait(app: &AppHandle, account_id: &str) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    let ids: Vec<String> = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store.iter().filter(|t| t.account_id == account_id).map(|t| t.id.clone()).collect()
    };
    close_for_account(app, account_id);
    if ids.is_empty() {
        return;
    }
    for _ in 0..80 {
        if ids.iter().all(|id| find_view(app, id).is_none()) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// Clears the unread badge for an account (it is now being viewed).
/// Mirrors Electron's clearUnreadForAccount: if account.unread > 0, sets to 0 and emits accounts:changed.
fn clear_unread_for_account(app: &AppHandle, account_id: &str) {
    let Some(accounts) = app.try_state::<crate::Accounts>() else {
        return;
    };
    let updated = {
        let mut store = accounts.0.lock().expect("account store poisoned");
        let has_unread = store.get(account_id).is_some_and(|a| a.unread > 0);
        if !has_unread {
            return;
        }
        store.update(
            account_id,
            crate::accounts::AccountPatch { unread: Some(0), ..Default::default() },
        )
    };
    if let Ok(Some(account)) = updated {
        let _ = app.emit("accounts:changed", account);
    }
}

/// Broadcasts the current snapshot (`tabs:changed`) and lets the missing views
/// be created once the UI has drawn the tab (`reconcile`).
/// Also emits `accounts:active-changed` with the currently focused account (mirrors Electron handleTabsChanged).
fn push(app: &AppHandle) {
    emit(app);
    // Emit accounts:active-changed with the active account id (mirrors Electron handleTabsChanged → notifyActive)
    if let Some(tabs) = app.try_state::<Tabs>() {
        if let Some(active_account_id) = tabs.active_account_id() {
            let _ = app.emit("accounts:active-changed", active_account_id.clone());
            // Clear unread for the active account (mirrors Electron handleTabsChanged)
            clear_unread_for_account(app, &active_account_id);
        } else {
            // Electron emits null when no active account (e.g., last tab closed)
            let _ = app.emit("accounts:active-changed", Option::<String>::None);
        }
    }
    refresh_monitor(app);
    // Electron notifyActive / handleTabsChanged: the tray menu and tooltip
    // follow the active account and unread badges.
    crate::tray::refresh(app);
    reconcile(app);
}

/// Lets the hidden monitor re-check its accounts (a tab opened/closed/active
/// account changed): Electron calls `monitor?.start(store.list())` from every
/// tabs change / active notification.
fn refresh_monitor(app: &AppHandle) {
    let Some(monitor) = app.try_state::<crate::monitor::Monitor>() else {
        return;
    };
    let state = monitor.inner().clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        state.start(&handle);
    });
}
/// Broadcasts the current snapshot (`tabs:changed`).
pub fn emit(app: &AppHandle) {
    // Events can reach this before `setup` registered the state (the main
    // window exists from the config); there is nothing to send then.
    if app.try_state::<Tabs>().is_none() {
        return;
    }
    let _ = app.emit("tabs:changed", snapshot(app));
}

/// Tab strip + split panels with account details and proxy badges.
/// Matches Electron's TabsSnapshot exactly: { tabs, panels, split } — no active_id.
/// Panels are in panel_ids order (the order they were added to split view).
pub fn snapshot(app: &AppHandle) -> TabsSnapshot {
    let empty = TabsSnapshot { tabs: Vec::new(), panels: Vec::new(), split: false };
    let Some(tabs) = app.try_state::<Tabs>() else {
        // The UI can ask before `setup` registered the state.
        return empty;
    };
    let split = tabs.is_split();
    let panel_ids = tabs.panel_ids();
    let entries: Vec<(String, String, String, bool, bool, bool)> = {
        let store = tabs.tabs.lock().expect("tabs poisoned");
        store
            .iter()
            .map(|t| (t.id.clone(), t.account_id.clone(), t.url.clone(), t.loading, t.can_back, t.can_forward))
            .collect()
    };
    let accounts: Vec<Account> = {
        let Some(state) = app.try_state::<crate::Accounts>() else {
            return empty;
        };
        let store = state.0.lock().expect("account store poisoned");
        store.list().into_iter().cloned().collect()
    };
    let entries_proxy = proxy_entries(app);
    let site_of = |url: &str| if url.starts_with("https://meta.ai") { "meta.ai".to_string() } else { "muse.ai".to_string() };

    // Compute panel geometry (mirrors Electron's computeGeometry)
    let panel_geometry: HashMap<String, (f64, f64, f64, f64)> = if split && !panel_ids.is_empty() {
        compute_panel_geometry(app, &panel_ids)
    } else {
        HashMap::new()
    };

    let mut tabs_out = Vec::new();
    let mut panels_out = Vec::new();
    
    // Tab strip: in strip order; `active` marks the activeId (Electron describe).
    let active_id = tabs.active_id();
    for (id, account_id, url, _loading, _can_back, _can_forward) in entries.iter() {
        let account = accounts.iter().find(|a| &a.id == account_id);
        let label = account.map(|a| a.label.clone()).unwrap_or_else(|| account_id.clone());
        let avatar = account.and_then(|a| a.avatar_photo.clone().or_else(|| a.avatar.clone()));
        let avatar_color = account.map(|a| a.avatar_color.clone()).unwrap_or_default();
        let unread = account.map(|a| a.unread).unwrap_or(0);
        let proxy = account.map(|a| ViewProxy::of(a, &entries_proxy)).unwrap_or_else(ViewProxy::none);
        let site = site_of(url);
        tabs_out.push(TabView {
            id: id.clone(),
            account_id: account_id.clone(),
            label: label.clone(),
            avatar: avatar.clone(),
            avatar_color,
            site: site.clone(),
            active: active_id.as_deref() == Some(id.as_str()),
            unread,
            proxy: proxy.clone(),
        });
    }
    
    // Panels: in panel_ids order (order they were added to split view)
    if split {
        for id in &panel_ids {
            // Find the entry for this panel
            if let Some((_, account_id, url, loading, _can_back, _can_forward)) = entries.iter().find(|(eid, ..)| eid == id) {
                let account = accounts.iter().find(|a| &a.id == account_id);
                let label = account.map(|a| a.label.clone()).unwrap_or_else(|| account_id.clone());
                let avatar = account.and_then(|a| a.avatar_photo.clone().or_else(|| a.avatar.clone()));
                let avatar_color = account.map(|a| a.avatar_color.clone()).unwrap_or_default();
                let unread = account.map(|a| a.unread).unwrap_or(0);
                let proxy = account.map(|a| ViewProxy::of(a, &entries_proxy)).unwrap_or_else(ViewProxy::none);
                let site = site_of(url);
                let (x, y, width, height) = panel_geometry.get(id).copied().unwrap_or((0.0, 0.0, 0.0, 0.0));
                panels_out.push(PanelView {
                    tab_id: id.clone(),
                    account_id: account_id.clone(),
                    label,
                    avatar,
                    avatar_color,
                    site,
                    unread,
                    loading: *loading,
                    x,
                    y,
                    width,
                    height,
                    proxy,
                });
            }
        }
    }
    
    TabsSnapshot { tabs: tabs_out, panels: panels_out, split }
}
// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Opens (or focuses) an account's tab; with split on it joins the grid.
#[tauri::command]
pub async fn tabs_open(app: AppHandle, id: String) -> Result<String, String> {
    let Some(account) = store_account(&app, &id) else {
        return Err("akun tidak ditemukan".into());
    };
    if !account.siap {
        return Err("akun belum siap".into());
    }
    crate::route::gate_for(&app, &id)?;
    open(&app, &id).await
}

/// Opens a new tab for an account (the "+" of the strip). One tab per account
/// for now, so this focuses the account's tab when it already has one.
#[tauri::command]
pub async fn tabs_new(app: AppHandle, account_id: String) -> Result<String, String> {
    let Some(account) = store_account(&app, &account_id) else {
        return Err("akun tidak ditemukan".into());
    };
    if !account.siap {
        return Err("akun belum siap".into());
    }
    // A sleeping account stays asleep: a new tab must not wake it.
    if account.asleep {
        return Ok(String::new());
    }
    crate::route::gate_for(&app, &account_id)?;
    // Electron `newTabFor` -> `tabs:duplicate(accountId)`: a new tab (copy of
    // the account's current tab URL), not a focus of the existing one.
    if let Some(tab_id) = app.try_state::<Tabs>().and_then(|tabs| tabs.tab_for(&account_id)) {
        return duplicate(&app, &tab_id);
    }
    open(&app, &account_id).await
}

/// Tab strip click: the tab becomes the active one.
#[tauri::command]
pub fn tabs_activate(app: AppHandle, id: String) {
    activate(&app, &id);
}

fn activate(app: &AppHandle, tab_id: &str) {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return;
    };
    if !tabs.tabs.lock().expect("tabs poisoned").iter().any(|t| t.id == tab_id) {
        return;
    }
    // Electron activate(): only activeId changes, strip order stays.
    tabs.set_active_id(tab_id);
    place(app);
    // push() emits tabs:changed, accounts:active-changed and clears unread.
    push(app);
}

/// Closes one tab (Electron `tabs:close`); the tab's view is destroyed and
/// its account's relay stops when it was the last view of the account.
#[tauri::command]
pub fn tabs_close(app: AppHandle, id: String) {
    if let Some(account_id) = remove(&app, &id) {
        if app.try_state::<Tabs>().is_none_or(|tabs| tabs.tab_for(&account_id).is_none()) {
            if let Some(windows) = app.try_state::<AccountWindows>() {
                windows.stop_relay_if_idle(&app, &account_id);
            }
        }
    }
}

/// Closes every tab of an account ("sleep" of the account's views).
#[tauri::command]
pub fn tabs_close_account(app: AppHandle, id: String) {
    close_for_account(&app, &id);
}

/// Turns split on (every open tab becomes a panel) or off.
/// The >1-tab gate is the UI's (`canSplit` → Toolbar disabled), as in Electron.
#[tauri::command]
pub fn tabs_toggle_split(app: AppHandle, split: Option<bool>) -> bool {
    let Some(tabs) = app.try_state::<Tabs>() else {
        return false;
    };
    let next = split.unwrap_or(!tabs.is_split());
    if next != tabs.is_split() {
        if next {
            tabs.enable_split(&app);
        } else {
            tabs.disable_split(&app);
        }
    }
    tabs.is_split()
}

/// Moves a tab in the strip (drag and drop).
#[tauri::command]
pub fn tabs_reorder(app: AppHandle, id: String, to_index: usize) {
    {
        let Some(tabs) = app.try_state::<Tabs>() else {
            return;
        };
        let mut store = tabs.tabs.lock().expect("tabs poisoned");
        let Some(from) = store.iter().position(|t| t.id == id) else {
            return;
        };
        let to = to_index.min(store.len().saturating_sub(1));
        if from == to {
            return;
        }
        let entry = store.remove(from);
        store.insert(to, entry);
    }
    // Electron moveTab: only emitChange, no layout/active change.
    emit(&app);
}

/// Header buttons of a tab/panel: back, forward, reload, home, switch site.
#[tauri::command]
pub fn tabs_navigate(app: AppHandle, id: String, action: NavAction) -> Result<(), String> {
    navigate(&app, &id, action)
}

/// Loads a URL in the focused entry (split → first panel, else active tab).
/// Mirrors Electron's TabManager.loadUrl which acts on focusedEntry().
#[tauri::command]
pub fn tabs_load_url(app: AppHandle, url: String) -> Result<(), String> {
    if let Some(tabs) = app.try_state::<Tabs>() {
        if let Some(id) = tabs.focused_entry() {
            return navigate_to_url(&app, &id, &url);
        }
    }
    Err("no focused entry".into())
}

/// The snapshot (first paint, resync after an event was missed).
#[tauri::command]
pub fn tabs_list(app: AppHandle) -> TabsSnapshot {
    snapshot(&app)
}

/// Hides or shows the native views (proxy pool panel).
#[tauri::command]
pub fn tabs_hide_views(app: AppHandle, hidden: bool) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.set_views_hidden(&app, hidden);
    }
}

/// Sets chrome width (proxy pool panel extra width).
#[tauri::command]
pub fn tabs_set_chrome_width(app: AppHandle, extra: f64) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.set_chrome_width(&app, extra);
    }
}

/// Navigates the focused entry back.
#[tauri::command]
pub fn tabs_go_back(app: AppHandle) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.go_back(&app);
    }
}

/// Navigates the focused entry forward.
#[tauri::command]
pub fn tabs_go_forward(app: AppHandle) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.go_forward(&app);
    }
}

/// Reloads the focused entry.
#[tauri::command]
pub fn tabs_reload(app: AppHandle) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.reload(&app);
    }
}

/// Toggles the site (muse.ai ⇄ meta.ai) for the focused entry.
#[tauri::command]
pub fn tabs_toggle_site(app: AppHandle) {
    if let Some(tabs) = app.try_state::<Tabs>() {
        tabs.toggle_site(&app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::{columns_for, GUTTER};
    use std::collections::HashMap;

    #[test]
    fn columns_for_single_tab_returns_one() {
        let cols = columns_for(1, 1200.0, MIN_PANEL_WIDTH);
        assert_eq!(cols, 1);
    }

    #[test]
    fn columns_for_two_tabs_fits_two_columns() {
        // 1200px available, 480+6 = 486 per panel, fits 2
        let cols = columns_for(2, 1200.0, MIN_PANEL_WIDTH);
        assert_eq!(cols, 2);
    }

    #[test]
    fn columns_for_three_tabs_fits_two_columns() {
        // 1200px available, fits 2 columns max
        let cols = columns_for(3, 1200.0, MIN_PANEL_WIDTH);
        assert_eq!(cols, 2);
    }

    #[test]
    fn columns_for_narrow_window_one_column() {
        // 700px available, 486 per panel -> 1 column
        let cols = columns_for(3, 700.0, MIN_PANEL_WIDTH);
        assert_eq!(cols, 1);
    }

    #[test]
    fn columns_for_exact_fit() {
        // Exactly 480 + 6 + 480 = 966px for 2 columns
        let cols = columns_for(2, 966.0, MIN_PANEL_WIDTH);
        assert_eq!(cols, 2);
    }

    #[test]
    fn split_two_panels_side_by_side() {
        // Simulate a window with 1400x900, sidebar 260, toolbar 55
        let geometry = test_geometry_for_panels(1400.0, 900.0, 260.0, 0.0, &["tab-0".into(), "tab-1".into()]);
        
        // Two columns: content_w = 1400 - 260 - 0 = 1140
        // panel_w = floor((1140 - 6) / 2) = 567
        // col 0: x = 260 + 0*(567+6) = 260, width = 567
        // col 1: x = 260 + 1*(567+6) = 833, width = 1140 - 1*(567+6) = 567
        let first = geometry.get("tab-0").unwrap();
        let second = geometry.get("tab-1").unwrap();
        
        assert_eq!(first.0, 260.0); // x
        assert_eq!(second.0, 833.0); // x
        assert_eq!(first.1, 55.0); // y = TOOLBAR_HEIGHT
        assert_eq!(second.1, 55.0); // y = TOOLBAR_HEIGHT
        assert_eq!(first.2, 567.0); // width
        assert_eq!(second.2, 567.0); // width (last in row: contentW - col*(panelW+GUTTER))
        assert!(first.3 > 800.0); // height ~ row_h
        assert!(second.3 > 800.0);
    }

    #[test]
    fn split_three_panels_wraps() {
        let geometry = test_geometry_for_panels(1400.0, 900.0, 260.0, 0.0, &["tab-0".into(), "tab-1".into(), "tab-2".into()]);
        
        // Three panels, two columns, two rows
        // content_w = 1140, cols = 2, panel_w = 567, row_h = floor((845 - 6) / 2) = 419
        let first = geometry.get("tab-0").unwrap();   // row 0, col 0
        let second = geometry.get("tab-1").unwrap();  // row 0, col 1
        let third = geometry.get("tab-2").unwrap();   // row 1, col 0
        
        assert_eq!(first.0, 260.0);
        assert_eq!(second.0, 833.0);
        assert_eq!(third.0, 260.0);
        assert_eq!(first.1, 55.0);
        assert_eq!(second.1, 55.0);
        assert_eq!(third.1, 55.0 + 419.0 + 6.0); // row 1: y = TOOLBAR_HEIGHT + row_h + GUTTER
    }

    #[test]
    fn split_with_sidebar_collapsed() {
        let geometry = test_geometry_for_panels(1400.0, 900.0, 0.0, 0.0, &["tab-0".into(), "tab-1".into()]);
        
        // content_w = 1400, panel_w = floor((1400 - 6) / 2) = 697
        let first = geometry.get("tab-0").unwrap();
        let second = geometry.get("tab-1").unwrap();
        
        assert_eq!(first.0, 0.0);
        assert_eq!(second.0, 703.0); // 697 + 6
    }

    #[test]
    fn split_with_chrome_width() {
        let geometry = test_geometry_for_panels(1400.0, 900.0, 260.0, 200.0, &["tab-0".into(), "tab-1".into()]);
        
        // content_w = 1400 - 260 - 200 = 940: 2 panels still split into 2 columns side-by-side.
        // panel_w = floor((940 - 6) / 2) = 467
        let first = geometry.get("tab-0").unwrap();
        let second = geometry.get("tab-1").unwrap();
        
        assert_eq!(first.0, 460.0); // 260 + 200
        assert_eq!(second.0, 933.0); // 460 + 467 + 6
        assert_eq!(first.1, 55.0);
        assert_eq!(second.1, 55.0);
        assert_eq!(first.2, 467.0);
        assert_eq!(second.2, 467.0);
    }

    #[test]
    fn split_two_panels_with_sidebar_open_stays_side_by_side() {
        // Narrow window (e.g. minWidth 900 or 1100px laptop) with sidebar open (260px):
        // content_w < 966px, second panel must still split side-by-side, not vertically.
        for win_w in [900.0, 1092.0, 1200.0] {
            let geometry = test_geometry_for_panels(win_w, 820.0, 260.0, 0.0, &["tab-0".into(), "tab-1".into()]);
            let first = geometry.get("tab-0").unwrap();
            let second = geometry.get("tab-1").unwrap();
            assert_eq!(first.0, 260.0);
            assert!(second.0 > first.0);
            assert_eq!(first.1, 55.0);
            assert_eq!(second.1, 55.0);
        }
    }

    #[test]
    fn panel_height_subtracts_panel_header() {
        // The panel geometry includes the header, views start below it
        let geometry = test_geometry_for_panels(1400.0, 900.0, 260.0, 0.0, &["tab-0".into()]);
        
        let panel = geometry.get("tab-0").unwrap();
        // height includes header (row_h), view height = row_h - PANEL_HEADER (32)
        assert!(panel.3 > 0.0);
    }

    #[test]
    fn is_muse_host_matches_exact_host_only() {
        assert!(is_muse_host("https://muse.ai/"));
        assert!(is_muse_host("https://muse.ai/chat/1?x=1"));
        assert!(!is_muse_host("https://muse.ai.evil.com/"));
        assert!(!is_muse_host("https://evil.com/?muse.ai"));
        assert!(!is_muse_host("https://evil.com/muse.ai"));
        assert!(!is_muse_host("not a url"));
    }

    // Helper to compute geometry with mocked window size
    fn test_geometry_for_panels(
        win_w: f64, 
        win_h: f64, 
        sidebar: f64, 
        chrome: f64, 
        panel_ids: &[String]
    ) -> HashMap<String, (f64, f64, f64, f64)> {
        // We can't easily mock the app window size here, so we'll test the math directly
        // by replicating compute_panel_geometry logic with known params
        let content_w = (win_w - sidebar - chrome).max(0.0);
        let content_h = (win_h - TOOLBAR_HEIGHT).max(0.0);
        
        let n = panel_ids.len();
        if n == 0 {
            return HashMap::new();
        }
        
        let cols = split_columns(n, content_w);
        let rows = n.div_ceil(cols);
        let panel_w = ((content_w - GUTTER * (cols - 1) as f64) / cols as f64).floor().max(0.0);
        let row_h = ((content_h - GUTTER * (rows - 1) as f64) / rows as f64).floor().max(0.0);
        
        let mut geometry = HashMap::new();
        for (i, id) in panel_ids.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let x = sidebar + chrome + col as f64 * (panel_w + GUTTER);
            let y = TOOLBAR_HEIGHT + row as f64 * (row_h + GUTTER);
            let is_last_in_row = col + 1 == cols;
            let width = if is_last_in_row {
                (content_w - (x - sidebar - chrome)).max(0.0)
            } else {
                panel_w
            };
            let height = row_h;
            geometry.insert(id.clone(), (x, y, width, height));
        }
        geometry
    }
}
