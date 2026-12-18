/**
 * Shared UI types.
 *
 * These mirror what the Rust core sends over `invoke`: Tauri serialises command
 * results field-for-field, so the Rust `#[serde(rename_all = "camelCase")]`
 * names are the ones used here (see `src-tauri/src/accounts.rs`,
 * `src-tauri/src/proxies.rs`).
 */

/** Scheme of a proxy entry. */
export type ProxyScheme = 'socks5' | 'http'

/** Pool status as shown in the table. */
export type ProxyStatus = 'bebas' | 'dipegang' | 'mati' | 'tag_salah'

/** Theme pick. `system` follows Windows. */
export type ThemeMode = 'system' | 'dark' | 'light'

/** UI language. */
export type Language = 'id' | 'en'

/** Settings persisted in `settings.json`. */
export type AppSettings = {
  notificationsEnabled: boolean
  theme: ThemeMode
  sidebarHidden: boolean
  language: Language
}

/** Partial settings change; omitted fields keep their value. */
export type SettingsPatch = Partial<AppSettings>

/**
 * Account row in the sidebar. Never carries proxy credentials.
 *
 * Tabs and the Muse view live in the account's own windows for now, so `unread`
 * and `asleep` are stored but nothing writes to them yet.
 */
export type Account = {
  id: string
  label: string
  /** Avatar as a data URL, captured from the logged-in Muse account. */
  avatar: string | null
  /** Profile folder name, `muse-<id>`; one per account. */
  partition: string
  /** Last URL visited in this account. */
  lastUrl: string
  /** A Muse session was seen in this profile. */
  loggedIn: boolean
  /** Profile name read from Muse, used as label unless edited. */
  profileName: string | null
  /** True once the user renamed the account; stops auto-relabeling. */
  nameEdited: boolean
  unread: number
  /** Kept for the sleep feature (step after tabs); always false for now. */
  asleep: boolean
  /** Proxy pool entry held by this account (`null` = direct connection). */
  proxyId: string | null
  /** `false` while the add-account popup is still open: the account is hidden. */
  siap: boolean
}

/** New account; `siap: false` makes it wait for the connection popup. */
export type AccountInput = {
  label?: string
  avatar?: string
  siap?: boolean
}

/** Result of `accounts_connect`: accepted, or refused with a reason. */
export type ConnectResult =
  | { ok: true; entry?: ProxyEntryView }
  | { ok: false; reason: 'missing' | 'held' }

/** Result of `accounts_change_proxy`: accepted with the updated account, or refused. */
export type ChangeProxyResult =
  | { ok: true; account: Account | null; entry?: ProxyEntryView | null }
  | { ok: false; reason: 'missing' | 'missing-proxy' | 'held' | 'unreachable' | 'unready' }

/** Last probe of a pool entry. */
export type ProxyProbe = {
  ipKeluar: string | null
  negaraKeluar: string | null
  latencyMs: number | null
  /** ISO timestamp of the probe. */
  waktu: string
}

/**
 * Pool entry as seen by the UI. Credentials never leave the Rust core:
 * `berKredensial` only says whether a user/password is stored.
 */
export type ProxyEntryView = {
  id: string
  host: string
  port: number
  skema: ProxyScheme
  /** ISO 3166-1 alpha-2 upper case; empty when unknown. */
  negara: string
  /** The tag follows what a probe sees (no tag was given). */
  negaraOtomatis: boolean
  status: ProxyStatus
  /** Account ids that used this entry. */
  dipakaiOleh: string[]
  /** Account currently connected through this entry. */
  dipakai: string | null
  probeTerakhir: ProxyProbe | null
  gagalBerturut: number
  gagalTerakhir: string | null
  gagalCause?: string | null
  /** The proxy answered but the exit country could not be verified. */
  negaraBelumTerverifikasi: boolean
  /** Account this entry is locked to. */
  lockAt: string | null
  /** When the lock was turned on (ISO). */
  lockWaktu: string | null
  /** Credentials are stored (the password itself is never sent here). */
  berKredensial?: boolean
}

/** Fields the pool table may edit; omitted fields stay as they are. */
export type ProxyPatch = {
  /** New country tag; empty + `auto` hands the tag back to probing. */
  negara?: string
  auto?: boolean
  /** Remember this entry for the account it is used by (lock). */
  histeresis?: boolean
}

/** One rejected or duplicate line of a bulk import. */
export type ProxyImportIssue = {
  /** 1-based line number in the pasted text. */
  line: number
  host: string
  port: number
  reason: string
}

/** Result of `proxies_import`. */
export type ProxyImportResult = {
  added: ProxyEntryView[]
  duplicates: ProxyImportIssue[]
  rejected: ProxyImportIssue[]
}

/** `proxies_remove` result: refused while an account holds or locks the entry. */
export type ProxyRemoveResult = {
  ok: boolean
  reason?: 'held' | 'missing'
  entries: ProxyEntryView[]
}

/**
 * Progress of a running probe (`pool:probe-progress`).
 *
 * The core reports one event per entry; `done`/`total` are filled in by the
 * panel as it counts them.
 */
export type ProxyProbeStatus = {
  id: string
  state: 'running' | 'ok' | 'failed'
  latencyMs?: number | null
  error?: string | null
  negara?: string | null
}

/** Bulk probe counters, kept by the pool panel across the per-entry events. */
export type ProxyProbeSummary = {
  /** Ids waiting in line (the one being measured is not counted). */
  pending: string[]
  total: number
  done: number
  ok: number
  failed: number
  warning: number
}

/** Tabs/split view (step after this one): Muse lives in its own windows now. */
export type TabsSnapshot = {
  tabs: unknown[]
  panels: unknown[]
  split: boolean
}

/** Update status shown in the sidebar (auto-update is OFF for this build). */
export type UpdateStatus =
  | { state: 'idle' }
  | { state: 'disabled'; reason: string }
  | { state: 'checking' }
  | { state: 'available'; version: string }
  | { state: 'downloading'; percent: number }
  | { state: 'ready'; version: string }
  | { state: 'none' }
  | { state: 'error'; message: string }
