//! System tray — Rust counterpart of Electron's `tray.ts`.
//!
//! One tray icon with a context menu:
//!   - Show / Hide (left click on the icon toggles the main window too)
//!   - Switch account (disabled section label)
//!   - one item per visible account (unread count prefixed, e.g. `● Chat - Wakwaw (2)`)
//!   - Quit (sets the quitting flag and exits; closing the window only hides it
//!     to the tray, so the app keeps running in the background like Electron).
//!
//! Tray tooltip shows the total unread count while the app is hidden in the
//! tray. The menu is rebuilt on `refresh` (account list, unread, language,
//! window visibility changed).

use crate::accounts::Account;
use crate::settings::Language;
use crate::Settings;
use crate::Accounts;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// Set by the tray Quit item (or the app-quit path) so the main window's close
/// request really closes the process instead of hiding to the tray.
pub static QUITTING: AtomicBool = AtomicBool::new(false);

/// The built tray icon (kept alive by Tauri; refreshed from here).
pub struct TrayState {
    icon: Mutex<Option<TrayIcon>>,
}

impl Default for TrayState {
    fn default() -> Self {
        Self { icon: Mutex::new(None) }
    }
}

fn tray_icon_png() -> Option<tauri::image::Image<'static>> {
    // Installer resource `tray.png` (same file Electron uses); falls back to
    // the bundled app icon when running from a debug build.
    static PNG: &[u8] = include_bytes!("../tray.png");
    tauri::image::Image::from_bytes(PNG).ok()
}

/// Strings the tray shows (port of Electron `main/i18n.ts`).
struct TrayStrings {
    app_name: &'static str,
    no_accounts: &'static str,
    hide: &'static str,
    show: &'static str,
    switch_account: &'static str,
    quit: &'static str,
}

fn strings(lang: Language) -> TrayStrings {
    match lang {
        Language::Id => TrayStrings {
            app_name: "MuseRoom",
            no_accounts: "Belum ada akun",
            hide: "Sembunyikan",
            show: "Tampilkan",
            switch_account: "Pindah akun",
            quit: "Keluar",
        },
        Language::En => TrayStrings {
            app_name: "MuseRoom",
            no_accounts: "No accounts",
            hide: "Hide",
            show: "Show",
            switch_account: "Switch account",
            quit: "Quit",
        },
    }
}

fn unread_tooltip(lang: Language, count: usize) -> String {
    match lang {
        Language::Id => format!("{count} balasan baru"),
        Language::En => format!("{count} new {}", if count == 1 { "reply" } else { "replies" }),
    }
}

/// Creates the tray icon and its handlers (called once in `setup`).
pub fn init(app: &AppHandle) {
    let icon = tray_icon_png();
    let mut builder = TrayIconBuilder::with_id("museroom-tray")
        // Left click toggles the window; the menu opens on right click.
        .show_menu_on_left_click(false)
        .tooltip("MuseRoom")
        .on_menu_event(|app, event| on_menu_event(app, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            // Left button release on the tray icon: toggle the main window.
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                toggle_main(tray.app_handle());
            }
        });
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }
    match builder.build(app) {
        Ok(tray) => {
            if let Some(state) = app.try_state::<TrayState>() {
                *state.icon.lock().expect("tray state poisoned") = Some(tray);
            }
            refresh(app);
        }
        Err(err) => eprintln!("[museroom] tray: {err}"),
    }
}

/// Removes the tray icon (before quit).
pub fn destroy(app: &AppHandle) {
    if let Some(state) = app.try_state::<TrayState>() {
        let _ = state.icon.lock().expect("tray state poisoned").take();
    }
    let _ = app.remove_tray_by_id("museroom-tray");
}

/// Rebuilds the tray menu + tooltip from the current accounts / settings /
/// window visibility (Electron `TrayController.refresh`).
pub fn refresh(app: &AppHandle) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    let tray = {
        let guard = state.icon.lock().expect("tray state poisoned");
        guard.clone()
    };
    let Some(tray) = tray else {
        return;
    };
    let lang = app
        .try_state::<Settings>()
        .map(|s| s.0.lock().expect("settings poisoned").get().language)
        .unwrap_or(Language::En);
    let strings = strings(lang);
    let accounts: Vec<Account> = app
        .try_state::<Accounts>()
        .map(|a| {
            a.0.lock()
                .expect("account store poisoned")
                .list()
                .into_iter()
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let total_unread: usize = accounts.iter().map(|a| a.unread.max(0) as usize).sum();

    let hidden_or_minimized = app
        .get_window("main")
        .map(|w| {
            let visible = w.is_visible().unwrap_or(false);
            let minimized = w.is_minimized().unwrap_or(false);
            !visible || minimized
        })
        .unwrap_or(true);

    // Tooltip surfaces the unread total while hidden in the tray.
    let tooltip = if total_unread > 0 {
        format!("{} - {}", strings.app_name, unread_tooltip(lang, total_unread))
    } else {
        strings.app_name.to_string()
    };
    let _ = tray.set_tooltip(Some(&tooltip));

    // Build the menu items (owned vec keeps the item handles alive while the
    // menu is assembled).
    let mut items: Vec<Box<dyn IsMenuItem<tauri::Wry>>> = Vec::new();
    let toggle_item = MenuItem::with_id(
        app,
        "toggle",
        if hidden_or_minimized { strings.show } else { strings.hide },
        true,
        None::<&str>,
    );
    if let Ok(item) = toggle_item {
        items.push(Box::new(item));
    }
    if let Ok(sep) = PredefinedMenuItem::separator(app) {
        items.push(Box::new(sep));
    }
    if let Ok(header) = MenuItem::with_id(app, "switch", strings.switch_account, false, None::<&str>) {
        items.push(Box::new(header));
    }
    if accounts.is_empty() {
        if let Ok(item) = MenuItem::with_id(app, "none", strings.no_accounts, false, None::<&str>) {
            items.push(Box::new(item));
        }
    } else {
        for account in &accounts {
            let label = if account.unread > 0 {
                // `●` marks unread (Electron uses a bullet) so it is visible
                // while the window is hidden in the tray.
                format!("● {} ({})", account.label, account.unread)
            } else {
                account.label.clone()
            };
            // Menu ids must be unique; the account id follows the prefix.
            let id = format!("account:{}", account.id);
            // `&` would be read as a mnemonic by the native menu: escape it.
            let text = label.replace('&', "&&");
            if let Ok(item) = MenuItem::with_id(app, id, text, true, None::<&str>) {
                items.push(Box::new(item));
            }
        }
    }
    if let Ok(sep) = PredefinedMenuItem::separator(app) {
        items.push(Box::new(sep));
    }
    if let Ok(quit) = MenuItem::with_id(app, "quit", strings.quit, true, None::<&str>) {
        items.push(Box::new(quit));
    }

    let refs: Vec<&dyn IsMenuItem<tauri::Wry>> = items.iter().map(|i| i.as_ref()).collect();
    if let Ok(menu) = Menu::with_items(app, &refs) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn on_menu_event(app: &AppHandle, id: &str) {
    match id {
        "toggle" => toggle_main(app),
        "quit" => quit(app),
        other => {
            if let Some(account_id) = other.strip_prefix("account:") {
                let app = app.clone();
                let id = account_id.to_string();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::accounts_show(app, id).await;
                });
            }
        }
    }
}

/// Shows, unminimizes and focuses the main window (reopen from tray, second
/// launch of the shortcut, or an account click) and reconnects the VPS tunnel
/// when "Sambungkan otomatis" is on (already-online tunnels are left alone).
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.show();
        let _ = window.set_focus();
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            crate::monitor::Monitor::auto_connect_vps(&handle).await;
        });
    }
    refresh(app);
}

/// Toggles the main window: hide when visible and not minimized, otherwise
/// show / unminimize / focus (Electron `TrayController.toggle`).
pub fn toggle_main(app: &AppHandle) {
    let Some(window) = app.get_window("main") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    if visible && !minimized {
        let _ = window.hide();
        refresh(app);
    } else {
        show_main(app);
    }
}

/// Quits the app (tray Quit item / `app:quit`).
pub fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::SeqCst);
    // Kill any running tunnel/ssh child before leaving (no orphans).
    crate::tunnel::shutdown_sync(app);
    destroy(app);
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_strings_follow_language() {
        assert_eq!(strings(Language::Id).quit, "Keluar");
        assert_eq!(strings(Language::En).quit, "Quit");
        assert_eq!(unread_tooltip(Language::En, 1), "1 new reply");
        assert_eq!(unread_tooltip(Language::En, 3), "3 new replies");
        assert_eq!(unread_tooltip(Language::Id, 3), "3 balasan baru");
    }
}
