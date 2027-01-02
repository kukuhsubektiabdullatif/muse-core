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

/** VPS connection mode (same ids as Gemuse). */
export type VpsMode = 'ssh' | 'socks' | 'http' | 'vless' | 'vmess'

/** VPS SSH authentication method. */
export type VpsAuth = 'password' | 'key' | 'agent'

/** Theme pick. `system` follows Windows. */
export type ThemeMode = 'system' | 'dark' | 'light'

/** UI language. */
export type Language = 'id' | 'en'

/** A skill saved by the user from the Skill Library panel. */
export type CustomSkill = {
  id: string
  name: string
  desc: string
  /** Prompt copied to the clipboard as-is. */
  content: string
}

/** Settings persisted in `settings.json`. */
export type AppSettings = {
  notificationsEnabled: boolean
  theme: ThemeMode
  sidebarHidden: boolean
  language: Language
  /** Absent in old/default literals; the backend always sends an array. */
  customSkills?: CustomSkill[]
}

/** Partial settings change; omitted fields keep their value. */
export type SettingsPatch = Partial<AppSettings>

/**
 * Account row in the sidebar. Never carries proxy credentials.
 *
 * Sleep (freezing an account's views) arrives in a later step: `asleep` is
 * stored but nothing writes to it yet.
 */
export type AvatarColor =
  | 'arang'
  | 'biru'
  | 'hutan'
  | 'plum'
  | 'burgundi'
  | 'hijau_laut'
  | 'tanah'
  | 'baja'

export const AVATAR_COLORS: AvatarColor[] = [
  'arang',
  'biru',
  'hutan',
  'plum',
  'burgundi',
  'hijau_laut',
  'tanah',
  'baja'
]

export const SLOT_STATUSES = ['aktif', 'daftar_tunggu', 'belum_login'] as const
export type SlotStatus = (typeof SLOT_STATUSES)[number]

/** Usage / quota snapshot read from Muse's subscription action. */
export type AccountUsage = {
  /** Plan label (e.g. "Free plan"). */
  plan: string
  /** Quota percentage used (0..100 as reported by Muse). */
  percentUsed: number
  /** "SUFFICIENT" / "EXHAUSTED" / ... */
  quotaStatus: string | null
  /** Unix seconds when the quota resets. */
  resetsAt: number | null
  /** Server subtitle, e.g. "Weekly limit resets on Dec 27". */
  statusSubtitle: string | null
  /** Server label, e.g. "0% used". */
  usedLabel: string | null
  topupLabel: string | null
  topupValueLabel: string | null
  topupBalance: number | null
  topupTotal: number | null
  /** ISO timestamp of the scan. */
  updatedAt: string
}

export type Account = {
  id: string
  label: string
  /** Login email of the Muse account (duplicate checks + login autofill). */
  email?: string
  /** Latest Muse usage / quota snapshot (refreshed in the background). */
  usage?: AccountUsage | null
  /** Avatar as a data URL, captured from the logged-in Muse account. */
  avatar: string | null
  /** Chosen avatar colour; used when there is no custom photo. */
  avatarColor: string
  /** Custom JPEG photo data URL (≤ 256 KB); takes priority over `avatar`. */
  avatarPhoto: string | null
  /** Manual slot status override (`aktif` / `daftar_tunggu` / `belum_login`). */
  statusManual: SlotStatus | null
  /** The one "Dipantau" (focal) account for the session monitor. */
  focal: boolean
  /** ISO timestamp of the last time the account was opened. */
  lastOpenedAt: string | null
  /** ISO timestamp of the last account activity (open, reply, login change). */
  lastActivityAt: string | null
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
  /** VPS profile this account routes through (`null` = pool/direct only). */
  vpsId: string | null
  /**
   * IANA timezone the account's Muse views report (empty = auto: follow the
   * exit country of the account's route - VPS profile country, else proxy).
   */
  timezone: string
  /** BCP-47 page locale (empty = auto, follow route country). */
  locale: string
  /** `false` while the add-account popup is still open: the account is hidden. */
  siap: boolean
}

/** New account; `siap: false` makes it wait for the connection popup. */
export type AccountInput = {
  label?: string
  email?: string
  avatar?: string
  avatarColor?: AvatarColor
  siap?: boolean
}

/** Result of `accounts_connect`: accepted, or refused with a reason. */
export type ConnectResult =
  | { ok: true; entry?: ProxyEntryView }
  | { ok: false; reason: 'missing' | 'held' }

/**
 * Result of `accounts_change_proxy`: accepted with the updated account, or refused.
 * `state` comes from the probe of the new entry's exit through the switched
 * session (the Change IP modal ignores it and closes on `ok`).
 */
export type ChangeProxyResult =
  | {
      ok: true
      account: Account | null
      entry?: ProxyEntryView | null
      /** Probe outcome of the new connection: ok, warn (bad tag/country unverified), off, error. */
      state?: 'ok' | 'warn' | 'off' | 'error'
      rolledBack?: boolean
    }
  | { ok: false; reason: 'missing' | 'missing-proxy' | 'held' | 'unreachable' | 'unready' }

/** Last probe of a pool entry. */
export type ProxyProbe = {
  ipKeluar: string | null
  negaraKeluar: string | null
  latencyMs: number | null
  /** ISO timestamp of the probe. */
  waktu: string
}

/** Online VPS route shown in the view headers while the tunnel wins over the pool. */
export type ViewVpsRoute = {
  /** VPS host the tunnel connects to. */
  host: string | null
  /** Active profile name. */
  name: string | null
}

/** IP · country · lock of the account's proxy, shown in tab/panel headers. */
export type ViewProxy = {
  /** Exit address of the last successful probe (never fires a new one). */
  ip: string | null
  negara: string | null
  /** The entry is locked to this account. */
  lock: boolean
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
  /** ISO country of the verified exit (last probe) or the tag; default timezone source. */
  negaraLokasi?: string
  /** Kelompok kuota pemilik entri (fork); null = entri manual. */
  groupId?: string | null
  /** Entri kelompok tidak lagi ada di daftar Webshare terakhir. */
  groupStale?: boolean
  /** Urutan manual baris di tabel pool (kecil = di atas). */
  sortOrder?: number
}

/** Fields the pool table may edit; omitted fields stay as they are. */
export type ProxyPatch = {
  /** New country tag; empty + `auto` hands the tag back to probing. */
  negara?: string
  auto?: boolean
  /** Lock this entry to the account holding it. */
  lock?: boolean
}

/** Rejected line of a bulk/JSON import (blank lines are skipped, not errors). */
export type ProxyRejectedIssue = {
  line: number
  reason: string
}

/** Accepted line whose host:port already existed (reported, not stored). */
export type ProxyDuplicateIssue = {
  line: number
  host: string
  port: number
}

/** Result of `proxies_import` / JSON import, same shape as Electron `ImportResult`. */
export type ProxyImportResult = {
  added: ProxyEntryView[]
  rejected: ProxyRejectedIssue[]
  duplicates: ProxyDuplicateIssue[]
}

/** `proxies_export_json` result. */
export type ProxyExportResult =
  | { ok: true; path: string; count: number }
  | { ok: false; reason: 'canceled' }

/** `proxies_import_json` result. */
export type ProxyJsonImportResult =
  | { ok: true; path: string; result: ProxyImportResult }
  | { ok: false; reason: 'canceled' | 'invalid-json' | 'too-large' }

/** `skills_export_json` result. */
export type SkillExportResult =
  | { ok: true; path: string; count: number }
  | { ok: false; reason: 'canceled' | 'write-failed' }

/** `skills_import_json` result; `reason` is an error message on bad files. */
export type SkillImportResult =
  | { ok: true; path: string; added: number }
  | { ok: false; reason: string }

/** Ringkasan isi file `.musecorebackup` (dipakai di pesan sukses). */
export type BackupSummary = {
  accounts: number
  proxies: number
  profiles: number
  keys: number
}

/** Hasil `backup_create` / `backup_restore` / `backup_undo`. */
export type BackupResult =
  | { ok: true; path?: string; summary?: BackupSummary }
  | { ok: false; reason: string }

/** Hasil `backup_pick_restore_file`: file terpilih + info header (tanpa password). */
export type BackupPickResult =
  | { ok: true; path: string; fileName: string; createdAt: string; version: number }
  | { ok: false; reason: string }

/** `proxies_remove` result: refused while an account holds or locks the entry. */
export type ProxyRemoveResult = {
  ok: boolean
  reason?: 'held' | 'missing'
  entries: ProxyEntryView[]
}

/**
 * Progress of the pool prober (`pool:probe-progress`), same as Electron's
 * `ProbeStatus` from `poolProber.ts`.
 */
export type ProxyProbeStatus = {
  running: boolean
  total: number
  done: number
  ok: number
  /** Entries where the proxy did not answer at all. */
  failed: number
  /** Alive, but bad tag or country not verifiable (not a failure). */
  warning: number
  /** Entry currently being probed, for the progress line. */
  current: string | null
}

/** VPS profile as seen by the UI; the stored secret never leaves the core. */
export type VpsProfileView = {
  id: string
  name: string
  mode: VpsMode
  host: string
  port: number
  user: string
  auth: VpsAuth
  /** Path to the SSH private key file (only for `mode: 'ssh'`, `auth: 'key'`). */
  keyPath: string
  /** Local SOCKS port; `0` = pick a free port automatically. */
  localPort: number
  /** A password/secret is stored (the value itself is never sent here). */
  hasSecret: boolean
  /** Account that locked this VPS to itself (exclusive, like the proxy pool). */
  lockAt: string | null
  /** ISO time the lock was turned on. */
  lockWaktu: string | null
  /** ISO country of the VPS exit (empty = unknown): default timezone of its accounts. */
  negara: string
  /** `negara` was auto-detected from the exit IP (not typed by the user). */
  negaraOtomatis: boolean
  /** Accounts currently using this VPS (an unlocked one may be shared). */
  dipakaiOleh: string[]
  /** Latest/primary account using it. */
  dipakai: string | null
}

/** Whole `vps.json` state as seen by the UI. */
export type VpsState = {
  profiles: VpsProfileView[]
  selected: string | null
  /** Block Muse while the tunnel is not online. */
  required: boolean
  /** Connect automatically and stay alive in the background. */
  autoConnect: boolean
}

/** Profile form input for `vps_save`; `id` absent/empty = create new. */
export type VpsInput = {
  id?: string | null
  name: string
  mode: VpsMode
  host: string
  port: number
  user: string
  auth: VpsAuth
  keyPath: string
  localPort: number
  /** ISO country of the VPS exit (2 letters, empty = unknown). */
  negara?: string
}

/** One entry of the "world time" timezone dropdown. */
export type TimezoneOption = {
  /** IANA id, e.g. `Asia/Singapore`. */
  id: string
  /** Display label, e.g. `Singapore (Asia/Singapore)`. */
  label: string
  /** Representative ISO country code. */
  country: string | null
  /** Default timezone of its country (most populated area). */
  defaultForCountry: boolean
}

/** Result of `accounts_timezones`: dropdown options + effective zone per account. */
export type TimezonesResult = {
  options: TimezoneOption[]
  /** accountId -> effective IANA id (absent = follows the PC clock). */
  effective: Record<string, string>
  /** accountId -> explicit stored choice (absent = auto, follow the route). */
  explicit: Record<string, string>
  /** accountId -> zone used on auto (route country), when known. */
  auto: Record<string, string>
  localeOptions: string[]
  localeEffective: Record<string, string>
  localeAuto: Record<string, string>
}

/** Live VPS tunnel status (`vps:status-changed`). */
export type VpsTunnelStatus = {
  state: 'off' | 'connecting' | 'online' | 'error'
  profileId: string | null
  host: string | null
  /** Local SOCKS5 port while online. */
  port: number | null
  error: string | null
}

/** Result of `accounts_assign_vps`. */
export type AssignVpsResult =
  | { ok: true; account: Account; vps: VpsState }
  | { ok: false; reason: 'missing' | 'missing-vps' | 'held' }

/** Pending SSH host-key confirmation (`vps:hostkey-prompt`). */
export type VpsHostkeyPrompt = {
  profileId: string
  host: string
  /** Raw ssh prompt with the fingerprint. */
  prompt: string
}

/** Result of `vps_test_exit_ip`. */
export type VpsExitIpResult = {
  ok: boolean
  ip: string | null
  country: string | null
  error: string | null
}

/** Pre-entry connection check (exit IP + location + timezone of an account). */
export type RouteCheck = {
  ok: boolean
  ip: string | null
  country: string | null
  city: string | null
  error: string | null
  route: 'vps' | 'proxy' | 'direct'
  routeLabel: string
  /** Effective IANA timezone, or null = PC clock. */
  timezone: string | null
  autoTimezone: string | null
  explicitTimezone: string
}

/**
 * Header line of an embedded Muse view: account, site and proxy. Rendered by
 * the panel headers (`PanelHeaders`); with split off the tab strip carries it.
 * Matches Electron's ViewHeader exactly.
 */
export type ViewHeader = {
  tabId: string
  accountId: string
  label: string
  avatar: string | null
  avatarColor?: string
  site: 'muse.ai' | 'meta.ai'
  unread: number
  /** The view is loading (panel spinner). */
  loading: boolean
  proxy: ViewProxy
}

/**
 * Panel header in split view — includes geometry (x, y, width, height in CSS px)
 * computed by the Rust side, matching Electron's AppPanel exactly.
 * Electron fields: tabId, accountId, label, avatar, site, unread, loading, x, y, width, height, proxy
 * (no canBack, canForward)
 */
export type AppPanel = ViewHeader & {
  /** Left position in CSS pixels (relative to window). */
  x: number
  /** Top position in CSS pixels (relative to window). */
  y: number
  /** Width in CSS pixels. */
  width: number
  /** Height in CSS pixels (includes the header row). */
  height: number
}

/** What a header button asks the view to do (`tabs_navigate`). */
export type NavAction = 'back' | 'forward' | 'reload' | 'home' | 'toggle-site'

/**
 * One tab of the strip: header data plus whether it is the content slot.
 * Matches Electron's AppTab exactly: id, accountId, label, avatar, site, active, unread, proxy
 * (no canBack, canForward, loading)
 */
export type AppTab = {
  id: string
  accountId: string
  label: string
  avatar: string | null
  avatarColor?: string
  site: 'muse.ai' | 'meta.ai'
  active: boolean
  /** Unread replies for this tab's account (drives the neon dot). */
  unread: number
  /** Proxy this tab's account is on, for the header chip. */
  proxy: ViewProxy
}

/**
 * Tabs + split state, pushed as `tabs:changed` and returned by `tabs_list`.
 * Matches Electron's TabsSnapshot exactly: { tabs, panels, split } — no activeId.
 *
 * `id` of the strip and `tabId` of the panels are tab ids; one tab per account,
 * so they match `accountId` one to one for now.
 */
export type TabsSnapshot = {
  tabs: AppTab[]
  panels: AppPanel[]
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
