//! Per-account browser timezone ("world time" in the add-account popup).
//!
//! An account can pin the timezone its Muse views report (`Intl.DateTimeFormat`,
//! `Date`, ...) so the site sees the local time of the proxy/VPS country (e.g.
//! Singapore -> `Asia/Singapore`) instead of the PC clock. The choice is stored
//! on the account (`Account.timezone`, an IANA id, empty = follow the exit
//! country of the account's route) and is applied when the view is created (and
//! after every page load) through the DevTools protocol
//! `Emulation.setTimezoneOverride`.
//!
//! The country -> timezone table mirrors Gemuse's `geo.ts` (most populated
//! area of the country), extended with a few extra territories.

use serde::Serialize;

/// One selectable timezone entry shown in the UI dropdown.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimezoneOption {
    /// IANA id, e.g. `Asia/Singapore`.
    pub id: String,
    /// Short label, e.g. `Singapore (UTC+8)`.
    pub label: String,
    /// Representative country code (ISO 3166-1 alpha-2), when known.
    pub country: Option<String>,
    /// True for the default timezone of its country (its most populated area).
    pub default_for_country: bool,
}

/// Country -> (IANA id, city label). Mirrors Gemuse `geo.ts`.
fn table() -> &'static [(&'static str, &'static str, &'static str)] {
    &[
        // Southeast Asia
        ("ID", "Asia/Jakarta", "Jakarta"),
        ("SG", "Asia/Singapore", "Singapore"),
        ("MY", "Asia/Kuala_Lumpur", "Kuala Lumpur"),
        ("TH", "Asia/Bangkok", "Bangkok"),
        ("VN", "Asia/Ho_Chi_Minh", "Ho Chi Minh"),
        ("PH", "Asia/Manila", "Manila"),
        // East Asia
        ("JP", "Asia/Tokyo", "Tokyo"),
        ("KR", "Asia/Seoul", "Seoul"),
        ("CN", "Asia/Shanghai", "Shanghai"),
        ("HK", "Asia/Hong_Kong", "Hong Kong"),
        ("TW", "Asia/Taipei", "Taipei"),
        // South Asia
        ("IN", "Asia/Kolkata", "Kolkata"),
        ("PK", "Asia/Karachi", "Karachi"),
        ("BD", "Asia/Dhaka", "Dhaka"),
        // Middle East
        ("AE", "Asia/Dubai", "Dubai"),
        ("SA", "Asia/Riyadh", "Riyadh"),
        ("TR", "Europe/Istanbul", "Istanbul"),
        // Oceania
        ("AU", "Australia/Sydney", "Sydney"),
        ("NZ", "Pacific/Auckland", "Auckland"),
        // Western & Northern Europe
        ("GB", "Europe/London", "London"),
        ("IE", "Europe/Dublin", "Dublin"),
        ("DE", "Europe/Berlin", "Berlin"),
        ("FR", "Europe/Paris", "Paris"),
        ("ES", "Europe/Madrid", "Madrid"),
        ("IT", "Europe/Rome", "Rome"),
        ("NL", "Europe/Amsterdam", "Amsterdam"),
        ("BE", "Europe/Brussels", "Brussels"),
        ("LU", "Europe/Luxembourg", "Luxembourg"),
        ("CH", "Europe/Zurich", "Zurich"),
        ("AT", "Europe/Vienna", "Vienna"),
        // Central, Eastern & Nordic Europe
        ("SE", "Europe/Stockholm", "Stockholm"),
        ("NO", "Europe/Oslo", "Oslo"),
        ("DK", "Europe/Copenhagen", "Copenhagen"),
        ("FI", "Europe/Helsinki", "Helsinki"),
        ("IS", "Atlantic/Reykjavik", "Reykjavik"),
        ("PL", "Europe/Warsaw", "Warsaw"),
        ("CZ", "Europe/Prague", "Prague"),
        ("RO", "Europe/Bucharest", "Bucharest"),
        ("GR", "Europe/Athens", "Athens"),
        ("PT", "Europe/Lisbon", "Lisbon"),
        ("RU", "Europe/Moscow", "Moscow"),
        ("UA", "Europe/Kyiv", "Kyiv"),
        // Americas
        ("US", "America/New_York", "New York"),
        ("CA", "America/Toronto", "Toronto"),
        ("MX", "America/Mexico_City", "Mexico City"),
        ("BR", "America/Sao_Paulo", "Sao Paulo"),
        ("AR", "America/Argentina/Buenos_Aires", "Buenos Aires"),
        ("CL", "America/Santiago", "Santiago"),
        ("CO", "America/Bogota", "Bogota"),
        ("PE", "America/Lima", "Lima"),
        // Africa
        ("ZA", "Africa/Johannesburg", "Johannesburg"),
        ("NG", "Africa/Lagos", "Lagos"),
        ("EG", "Africa/Cairo", "Cairo"),
        ("KE", "Africa/Nairobi", "Nairobi"),
        // Extra common territories
        ("KH", "Asia/Phnom_Penh", "Phnom Penh"),
        ("MM", "Asia/Yangon", "Yangon"),
        ("LK", "Asia/Colombo", "Colombo"),
        ("NP", "Asia/Kathmandu", "Kathmandu"),
        ("MN", "Asia/Ulaanbaatar", "Ulaanbaatar"),
        ("IL", "Asia/Jerusalem", "Jerusalem"),
        ("QA", "Asia/Qatar", "Doha"),
        ("KW", "Asia/Kuwait", "Kuwait"),
        ("BH", "Asia/Bahrain", "Manama"),
        ("OM", "Asia/Muscat", "Muscat"),
        ("JO", "Asia/Amman", "Amman"),
        ("LB", "Asia/Beirut", "Beirut"),
        ("BA", "Europe/Sarajevo", "Sarajevo"),
        ("RS", "Europe/Belgrade", "Belgrade"),
        ("BG", "Europe/Sofia", "Sofia"),
        ("HR", "Europe/Zagreb", "Zagreb"),
        ("SK", "Europe/Bratislava", "Bratislava"),
        ("SI", "Europe/Ljubljana", "Ljubljana"),
        ("HU", "Europe/Budapest", "Budapest"),
        ("LT", "Europe/Vilnius", "Vilnius"),
        ("LV", "Europe/Riga", "Riga"),
        ("EE", "Europe/Tallinn", "Tallinn"),
        ("BY", "Europe/Minsk", "Minsk"),
        ("KZ", "Asia/Almaty", "Almaty"),
        ("UZ", "Asia/Tashkent", "Tashkent"),
        ("CR", "America/Costa_Rica", "San Jose"),
        ("PA", "America/Panama", "Panama"),
        ("DO", "America/Santo_Domingo", "Santo Domingo"),
        ("GT", "America/Guatemala", "Guatemala"),
        ("EC", "America/Guayaquil", "Guayaquil"),
        ("VE", "America/Caracas", "Caracas"),
        ("UY", "America/Montevideo", "Montevideo"),
        ("PR", "America/Puerto_Rico", "San Juan"),
        ("MA", "Africa/Casablanca", "Casablanca"),
        ("TN", "Africa/Tunis", "Tunis"),
        ("DZ", "Africa/Algiers", "Algiers"),
        ("GH", "Africa/Accra", "Accra"),
        ("ET", "Africa/Addis_Ababa", "Addis Ababa"),
        ("TZ", "Africa/Dar_es_Salaam", "Dar es Salaam"),
        // Additional cities of large/multi-zone countries (the first entry of a
        // country above stays its default).
        ("ID", "Asia/Makassar", "Makassar"),
        ("ID", "Asia/Jayapura", "Jayapura"),
        ("ID", "Asia/Pontianak", "Pontianak"),
        ("MY", "Asia/Kuching", "Kuching"),
        ("US", "America/Chicago", "Chicago"),
        ("US", "America/Denver", "Denver"),
        ("US", "America/Los_Angeles", "Los Angeles"),
        ("US", "America/Phoenix", "Phoenix"),
        ("US", "America/Anchorage", "Anchorage"),
        ("US", "Pacific/Honolulu", "Honolulu"),
        ("CA", "America/Vancouver", "Vancouver"),
        ("CA", "America/Winnipeg", "Winnipeg"),
        ("CA", "America/Halifax", "Halifax"),
        ("CA", "America/St_Johns", "St. John's"),
        ("AU", "Australia/Melbourne", "Melbourne"),
        ("AU", "Australia/Brisbane", "Brisbane"),
        ("AU", "Australia/Perth", "Perth"),
        ("AU", "Australia/Adelaide", "Adelaide"),
        ("AU", "Australia/Darwin", "Darwin"),
        ("AU", "Australia/Hobart", "Hobart"),
        ("BR", "America/Manaus", "Manaus"),
        ("BR", "America/Fortaleza", "Fortaleza"),
        ("BR", "America/Recife", "Recife"),
        ("BR", "America/Belem", "Belem"),
        ("MX", "America/Monterrey", "Monterrey"),
        ("MX", "America/Cancun", "Cancun"),
        ("MX", "America/Tijuana", "Tijuana"),
        ("ES", "Atlantic/Canary", "Canary Islands"),
        ("PT", "Atlantic/Azores", "Azores"),
        ("RU", "Asia/Yekaterinburg", "Yekaterinburg"),
        ("RU", "Asia/Novosibirsk", "Novosibirsk"),
        ("RU", "Asia/Krasnoyarsk", "Krasnoyarsk"),
        ("RU", "Asia/Irkutsk", "Irkutsk"),
        ("RU", "Asia/Vladivostok", "Vladivostok"),
        ("NZ", "Pacific/Chatham", "Chatham Islands"),
        ("CL", "Pacific/Easter", "Easter Island"),
        ("EC", "Pacific/Galapagos", "Galapagos"),
    ]
}

/// All timezones offered in the dropdown (sorted by label).
pub fn options() -> Vec<TimezoneOption> {
    let mut seen: Vec<&str> = Vec::new();
    let mut list: Vec<TimezoneOption> = table()
        .iter()
        .map(|(code, id, city)| {
            let default = !seen.contains(code);
            if default {
                seen.push(code);
            }
            TimezoneOption {
                id: (*id).to_string(),
                label: format!("{city} ({id})"),
                country: Some((*code).to_string()),
                default_for_country: default,
            }
        })
        .collect();
    list.sort_by(|a, b| a.label.cmp(&b.label));
    list
}

/// `true` for an IANA timezone id we accept (a known entry from the table).
pub fn is_valid(id: &str) -> bool {
    let id = id.trim();
    !id.is_empty() && table().iter().any(|(_, tz, _)| *tz == id)
}

/// Normalizes a stored/entered timezone: empty or unknown -> `None`.
pub fn normalize(raw: &str) -> Option<String> {
    let id = raw.trim();
    if is_valid(id) {
        Some(id.to_string())
    } else {
        None
    }
}

/// Timezone for an ISO country code (empty/unknown -> `None`). The first
/// entry of a country in the table is its default (most populated area).
pub fn for_country(country: &str) -> Option<String> {
    let code = country.trim().to_uppercase();
    if code.is_empty() {
        return None;
    }
    table()
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|(_, tz, _)| (*tz).to_string())
}

/// Timezone an account uses when it has no explicit choice: the country of
/// its exit route. Order: the online VPS profile's country, the pool entry's
/// last verified exit country (or tag), the hovered/selected fallback country.
pub fn resolve(explicit: Option<&str>, vps_country: Option<&str>, proxy_country: Option<&str>) -> Option<String> {
    if let Some(id) = explicit.and_then(normalize) {
        return Some(id);
    }
    for country in [vps_country, proxy_country].into_iter().flatten() {
        if let Some(id) = for_country(country) {
            return Some(id);
        }
    }
    None
}

/// Country -> BCP-47 locale reported by the account's views on auto, so the
/// page language follows the exit country like Android (JP -> ja-JP).
/// Only countries in the timezone table need an entry; unknown -> PC locale.
pub fn locale_for_country(country: &str) -> Option<String> {
    let code = country.trim().to_uppercase();
    let loc = match code.as_str() {
        "ID" => "id-ID", "SG" => "en-SG", "MY" => "ms-MY", "TH" => "th-TH",
        "VN" => "vi-VN", "PH" => "en-PH", "JP" => "ja-JP", "KR" => "ko-KR",
        "CN" => "zh-CN", "HK" => "zh-HK", "TW" => "zh-TW", "IN" => "en-IN",
        "PK" => "ur-PK", "BD" => "bn-BD", "AE" => "ar-AE", "SA" => "ar-SA",
        "TR" => "tr-TR", "AU" => "en-AU", "NZ" => "en-NZ", "GB" => "en-GB",
        "IE" => "en-IE", "DE" => "de-DE", "FR" => "fr-FR", "ES" => "es-ES",
        "IT" => "it-IT", "NL" => "nl-NL", "BE" => "nl-BE", "LU" => "fr-LU",
        "CH" => "de-CH", "AT" => "de-AT", "SE" => "sv-SE", "NO" => "nb-NO",
        "DK" => "da-DK", "FI" => "fi-FI", "IS" => "is-IS", "PL" => "pl-PL",
        "CZ" => "cs-CZ", "RO" => "ro-RO", "GR" => "el-GR", "PT" => "pt-PT",
        "RU" => "ru-RU", "UA" => "uk-UA", "US" => "en-US", "CA" => "en-CA",
        "MX" => "es-MX", "BR" => "pt-BR", "AR" => "es-AR", "CL" => "es-CL",
        "CO" => "es-CO", "PE" => "es-PE", "ZA" => "en-ZA", "NG" => "en-NG",
        "EG" => "ar-EG", "KE" => "en-KE", "KH" => "km-KH", "MM" => "my-MM",
        "LK" => "si-LK", "NP" => "ne-NP", "MN" => "mn-MN", "IL" => "he-IL",
        "QA" => "ar-QA", "KW" => "ar-KW", "BH" => "ar-BH", "OM" => "ar-OM",
        "JO" => "ar-JO", "LB" => "ar-LB", "BA" => "bs-BA", "RS" => "sr-RS",
        "BG" => "bg-BG", "HR" => "hr-HR", "SK" => "sk-SK", "SI" => "sl-SI",
        "HU" => "hu-HU", "LT" => "lt-LT", "LV" => "lv-LV", "EE" => "et-EE",
        "BY" => "be-BY", "KZ" => "kk-KZ", "UZ" => "uz-UZ", "CR" => "es-CR",
        "PA" => "es-PA", "DO" => "es-DO", "GT" => "es-GT", "EC" => "es-EC",
        "VE" => "es-VE", "UY" => "es-UY", "PR" => "es-PR", "MA" => "ar-MA",
        "TN" => "ar-TN", "DZ" => "ar-DZ", "GH" => "en-GH", "ET" => "am-ET",
        "TZ" => "sw-TZ",
        _ => return None,
    };
    Some(loc.to_string())
}

/// Locales offered in the per-account language dropdown (manual presets).
pub fn locale_options() -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for (code, _, _) in table() {
        if let Some(loc) = locale_for_country(code) {
            if !list.contains(&loc) {
                list.push(loc);
            }
        }
    }
    list.sort();
    list
}

/// Normalizes a stored/entered locale: only known presets are accepted.
pub fn normalize_locale(raw: &str) -> Option<String> {
    let id = raw.trim();
    locale_options().into_iter().find(|loc| loc.eq_ignore_ascii_case(id))
}


// ---------------------------------------------------------------------------
// Runtime: resolve an account's timezone and apply it to its views
// ---------------------------------------------------------------------------

use tauri::{AppHandle, Manager};

/// Timezone an account should use right now: its explicit choice, else the
/// country of its route binding - the VPS profile bound to it, otherwise its
/// pool proxy. `None` = follow the PC clock.
pub fn effective_for(app: &AppHandle, account_id: &str) -> Option<String> {
    let explicit = {
        let accounts = app.try_state::<crate::Accounts>()?;
        let store = accounts.0.lock().ok()?;
        store.get(account_id)?.timezone.clone()
    };
    resolve(Some(explicit.as_str()), None, None).or_else(|| auto_for(app, account_id))
}

/// Timezone an account would use on auto (explicit choice ignored): the
/// country of its route binding - VPS profile, otherwise pool proxy.
pub fn auto_for(app: &AppHandle, account_id: &str) -> Option<String> {
    resolve(None, route_country(app, account_id).as_deref(), None)
}

/// Exit country of the account's route binding: VPS profile, else pool proxy.
pub fn route_country(app: &AppHandle, account_id: &str) -> Option<String> {
    let account = {
        let accounts = app.try_state::<crate::Accounts>()?;
        let store = accounts.0.lock().ok()?;
        store.get(account_id)?.clone()
    };
    if let Some(country) = account.vps_id.as_deref().and_then(|id| {
        let vps = app.try_state::<crate::Vps>()?;
        let store = vps.0.lock().ok()?;
        store.country_of(id)
    }) {
        return Some(country);
    }
    account.proxy_id.as_deref().and_then(|pid| {
        let proxies = app.try_state::<crate::Proxies>()?;
        let pool = proxies.0.lock().ok()?;
        pool.view(pid).map(|v| v.negara_lokasi).filter(|c| !c.is_empty())
    })
}

/// Locale an account uses on auto (explicit choice ignored).
pub fn locale_auto_for(app: &AppHandle, account_id: &str) -> Option<String> {
    route_country(app, account_id).and_then(|c| locale_for_country(&c))
}

/// Locale an account should report right now: explicit choice, else the
/// route country. `None` = follow the PC locale.
pub fn locale_effective_for(app: &AppHandle, account_id: &str) -> Option<String> {
    let explicit = {
        let accounts = app.try_state::<crate::Accounts>()?;
        let store = accounts.0.lock().ok()?;
        store.get(account_id)?.locale.clone()
    };
    normalize_locale(&explicit).or_else(|| locale_auto_for(app, account_id))
}

/// Applies (or clears with `None`) the timezone of a live view through the
/// DevTools protocol `Emulation.setTimezoneOverride`. Fire-and-forget: errors
/// only get logged, the view keeps working on the PC clock.
pub fn apply_to_view(view: &tauri::Webview, tz: Option<&str>, locale: Option<&str>) {
    #[cfg(windows)]
    {
        use ::windows::core::PCWSTR;
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        let id = tz.unwrap_or("").to_string();
        let locale_id = locale.unwrap_or("").to_string();
        let sent = view.with_webview(move |platform| {
            let result: Result<(), String> = (|| unsafe {
                let core = platform.controller().CoreWebView2().map_err(|e| e.to_string())?;
                let params = serde_json::json!({ "timezoneId": id }).to_string();
                let method = ::windows::core::HSTRING::from("Emulation.setTimezoneOverride");
                let params = ::windows::core::HSTRING::from(params);
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, _json| {
                    if hr.is_err() {
                        eprintln!("[musecore] timezone override gagal: {hr:?}");
                    }
                    Ok(())
                }));
                core.CallDevToolsProtocolMethod(
                    PCWSTR::from_raw(method.as_ptr()),
                    PCWSTR::from_raw(params.as_ptr()),
                    &handler,
                )
                .map_err(|e| e.to_string())?;
                // Per-account language follows the exit country (Android
                // parity): navigator.language / Intl locale of the page.
                let locale_params =
                    serde_json::json!({ "locale": locale_id }).to_string();
                let locale_method =
                    ::windows::core::HSTRING::from("Emulation.setLocaleOverride");
                let locale_params = ::windows::core::HSTRING::from(locale_params);
                let locale_handler =
                    CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                        move |hr, _json| {
                            if hr.is_err() {
                                eprintln!("[musecore] locale override gagal: {hr:?}");
                            }
                            Ok(())
                        },
                    ));
                let _ = core.CallDevToolsProtocolMethod(
                    PCWSTR::from_raw(locale_method.as_ptr()),
                    PCWSTR::from_raw(locale_params.as_ptr()),
                    &locale_handler,
                );
                Ok(())
            })();
            if let Err(err) = result {
                eprintln!("[musecore] timezone view: {err}");
            }
        });
        if let Err(err) = sent {
            eprintln!("[musecore] timezone view: {err}");
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (view, tz, locale);
    }
}

/// Which account a webview label belongs to: a tab (`tab-N`), a hidden
/// monitor view (`monitor-<account>`) or a standalone window (`muse-<id>-<n>`).
fn owner_of_label(app: &AppHandle, label: &str) -> Option<String> {
    if let Some(rest) = label.strip_prefix("monitor-") {
        return Some(rest.to_string());
    }
    if label.starts_with("muse-") {
        let windows = app.try_state::<crate::windows::AccountWindows>()?;
        return windows.owner_of(label);
    }
    let tabs = app.try_state::<crate::tabs::Tabs>()?;
    let store = tabs.tabs.lock().ok()?;
    store.iter().find(|t| t.id == label).map(|t| t.account_id.clone())
}

/// Resolves the account owning a live webview (tab, hidden monitor view or
/// standalone account window) and applies its effective timezone.
pub fn apply_for_view_label(view: &tauri::Webview) {
    let app = view.app_handle();
    if let Some(owner) = owner_of_label(app, view.label()) {
        let tz = effective_for(app, &owner);
        let locale = locale_effective_for(app, &owner);
        apply_to_view(view, tz.as_deref(), locale.as_deref());
    }
}

/// Re-applies the account's timezone to every live view it owns (after the
/// account's timezone or its route country changed; no reload needed).
pub fn apply_account_views(app: &AppHandle, account_id: &str) {
    let tz = effective_for(app, account_id);
    let locale = locale_effective_for(app, account_id);
    let views = app.webviews();
    for (label, view) in views {
        if owner_of_label(app, &label).as_deref() == Some(account_id) {
            apply_to_view(&view, tz.as_deref(), locale.as_deref());
        }
    }
}

/// Re-applies the timezone of every account bound to a VPS profile (its
/// country may have changed, or the profile's tunnel came online/offline).
pub fn apply_accounts_for_vps(app: &AppHandle, profile_id: &str) {
    let ids: Vec<String> = {
        let Some(accounts) = app.try_state::<crate::Accounts>() else {
            return;
        };
        let store = accounts.0.lock().expect("account store poisoned");
        store
            .list()
            .into_iter()
            .filter(|a| a.vps_id.as_deref() == Some(profile_id))
            .map(|a| a.id.clone())
            .collect()
    };
    for id in ids {
        apply_account_views(app, &id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn country_maps_to_city_timezone() {
        assert_eq!(for_country("sg").as_deref(), Some("Asia/Singapore"));
        assert_eq!(for_country("ID").as_deref(), Some("Asia/Jakarta"));
        assert_eq!(for_country("").as_deref(), None);
        assert_eq!(for_country("ZZ").as_deref(), None);
        assert_eq!(normalize("  Asia/Tokyo  ").as_deref(), Some("Asia/Tokyo"));
        assert_eq!(normalize("Mars/Olympus"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn explicit_choice_beats_route_country() {
        assert_eq!(
            resolve(Some("Asia/Tokyo"), Some("SG"), Some("US")).as_deref(),
            Some("Asia/Tokyo")
        );
        // Garbage explicit value falls back to the route country.
        assert_eq!(resolve(Some("???") , Some("SG"), None).as_deref(), Some("Asia/Singapore"));
        assert_eq!(resolve(None, None, Some("jp")).as_deref(), Some("Asia/Tokyo"));
        assert_eq!(resolve(None, None, None), None);
    }

    #[test]
    fn locale_follows_country() {
        assert_eq!(locale_for_country("JP").as_deref(), Some("ja-JP"));
        assert_eq!(locale_for_country("id").as_deref(), Some("id-ID"));
        assert_eq!(locale_for_country("ZZ"), None);
        assert_eq!(normalize_locale("ja-jp").as_deref(), Some("ja-JP"));
        assert_eq!(normalize_locale("xx-YY"), None);
    }

    #[test]
    fn options_are_sorted_and_unique() {
        let opts = options();
        assert!(opts.len() > 40);
        let mut ids: Vec<&str> = opts.iter().map(|o| o.id.as_str()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "timezone ids must be unique");
        assert!(opts.iter().any(|o| o.id == "Asia/Singapore"));
        // Exactly one default timezone per country; Indonesia's is Jakarta.
        let id_defaults: Vec<&TimezoneOption> = opts
            .iter()
            .filter(|o| o.country.as_deref() == Some("ID") && o.default_for_country)
            .collect();
        assert_eq!(id_defaults.len(), 1);
        assert_eq!(id_defaults[0].id, "Asia/Jakarta");
    }
}
