/**
 * `window.muse` for the Tauri build.
 *
 * The React UI was written against the Electron preload API; this module keeps
 * that surface and implements it with Tauri commands/events, so the components
 * did not need rewriting. Pieces the Rust core does not have yet (auto-update)
 * are stubbed and say so honestly instead of pretending to work.
 */
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getVersion } from '@tauri-apps/api/app'
import type {
  Account,
  AccountInput,
  AppSettings,
  AssignVpsResult,
  ChangeProxyResult,
  ConnectResult,
  ProxyEntryView,
  ProxyExportResult,
  ProxyImportResult,
  ProxyJsonImportResult,
  ProxyPatch,
  SkillExportResult,
  SkillImportResult,
  ProxyProbeStatus,
  BackupPickResult,
  BackupResult,
  NavAction,
  ProxyRemoveResult,
  RouteCheck,
  TabsSnapshot,
  TimezonesResult,
  UpdateStatus,
  VpsExitIpResult,
  VpsHostkeyPrompt,
  VpsInput,
  VpsState,
  VpsTunnelStatus
} from './types'

// ---------------------------------------------------------------------------
// Bridge for pieces that are not ported yet
// ---------------------------------------------------------------------------

/** Auto-update is OFF for this build (decided for the Tauri version). */
const UPDATE_STATUS: UpdateStatus = {
  state: 'disabled',
  reason: 'Auto-update is off for the Tauri build.'
}

/** Listens with a clean unsubscribe, tolerating a missing event system. */
function on<T>(event: string, cb: (payload: T) => void): () => void {
  let disposed = false
  let unlisten: UnlistenFn | null = null
  listen<T>(event, (e) => {
    if (!disposed) cb(e.payload)
  })
    .then((fn) => {
      if (disposed) fn()
      else unlisten = fn
    })
    .catch((err) => console.error(`listen(${event}) failed:`, err))
  return () => {
    disposed = true
    unlisten?.()
    unlisten = null
  }
}

/** Resolves on the next tick, for stubs that answer "nothing yet". */
function later<T>(value: T): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(value), 0))
}

/** An event nobody emits yet: the UI just keeps its current state. */
function noEvent<T>(): (cb: (payload: T) => void) => () => void {
  return () => () => undefined
}

/** Runs `action` in a tab: the named one, else the active tab (`none` when no tab is open). */
async function navigateTab(id: string | undefined, action: NavAction): Promise<void> {
  if (!id) return
  await invoke('tabs_navigate', { id, action }).catch((err) => console.error('tabs_navigate failed:', err))
}

/** The tab a header button acts on when it was not told which one:
 *  split view → first panel; normal view → first (active) tab. */
async function currentTab(named: string | undefined): Promise<string | undefined> {
  if (named) return named
  const snapshot = await invoke<TabsSnapshot>('tabs_list').catch(() => null)
  return snapshot?.panels[0]?.tabId ?? snapshot?.tabs[0]?.id
}

const api = {
  // ---- Accounts -----------------------------------------------------------
  /** Confirmed accounts only; one waiting for the popup is hidden. */
  listAccounts: (): Promise<Account[]> => invoke<Account[]>('accounts_list'),
  addAccount: (input?: AccountInput): Promise<Account | null> =>
    invoke<Account>('accounts_add', { input: { siap: false, ...input } }).catch((err) => {
      console.error('accounts_add failed:', err)
      return null
    }),
  removeAccount: (id: string): Promise<void> => invoke('accounts_remove', { id }),
  /** Result of the add-account connection popup (chosen entry or null) + lock. */
  connectAccount: (id: string, proxyId: string | null, lock?: boolean): Promise<ConnectResult> =>
    invoke<ConnectResult>('accounts_connect', { id, proxyId, lock: !!lock }),
  /** Connection popup closed without a choice: drop the unconfirmed account. */
  cancelAccount: (id: string): Promise<void> => invoke('accounts_cancel', { id }),
  /**
   * Header "Change IP": switch an account to another pool entry (or direct).
   * The core refuses with `{ ok: false, reason }` (held, unreachable, ...).
   */
  changeAccountProxy: (id: string, proxyId: string | null, lock?: boolean): Promise<ChangeProxyResult> =>
    invoke<ChangeProxyResult>('accounts_change_proxy', { id, proxyId: proxyId, lock: !!lock }),
  updateAccount: (id: string, patch: Partial<Account>): Promise<Account | undefined> =>
    invoke<Account | null>('accounts_update', { id, patch }).then((a) => a ?? undefined),
  /** Shows the account in the main window: opens or focuses its tab. */
  showAccount: (id: string): Promise<void> => invoke('accounts_show', { id }),
  /** Tempel teks skill ke kotak chat Muse akun ini (tidak mengirim; user tekan Enter). */
  prefillSkill: (id: string, text: string): Promise<void> => invoke('skill_prefill', { id, text }),
  onLinkOpenedExternal: (cb: (host: string) => void): (() => void) => on('link:opened-external', cb),
  onLinkOpenFailed: (cb: (host: string) => void): (() => void) => on('link:open-failed', cb),
  /** Standalone Muse window (header "open window", sidebar ⧉). */
  openInWindow: (id: string): Promise<void> => invoke('accounts_open_window', { id }),
  /** Account ids with at least one standalone Muse window open. */
  openAccountIds: (): Promise<string[]> => invoke<string[]>('accounts_open_ids'),
  /** Timezone dropdown options + effective zone per account. */
  getTimezones: (): Promise<TimezonesResult> => invoke<TimezonesResult>('accounts_timezones'),
  /** Pre-entry check: exit IP, location and timezone for the account's route. */
  checkRoute: (id: string): Promise<RouteCheck> => invoke<RouteCheck>('accounts_check_route', { id }),
  /** Account ids with a hidden background monitor tab running. */
  monitoredAccountIds: (): Promise<string[]> => invoke<string[]>('accounts_monitored'),
  /** Refresh Muse usage/quota snapshots of live accounts; returns updated count. */
  refreshUsage: (): Promise<number> => invoke<number>('usage_refresh'),
  getActive: (): Promise<string | null> => invoke<string | null>('accounts_active'),
  /**
   * Sleep closes the account's tabs and clears its unread count (its views and
   * relay go away); wake only clears the flag. Same as the Electron build.
   */
  sleepAccount: (id: string): Promise<void> => invoke('accounts_sleep', { id }),
  wakeAccount: (id: string): Promise<void> => invoke('accounts_wake', { id }),
  getVersion: (): Promise<string> => getVersion(),
  /** Quit the app (the main window close only hides it to the tray). */
  quit: (): Promise<void> => invoke('app_quit'),
  openExternal: (url: string): Promise<void> => invoke('app_open_external', { url }),

  // ---- Split view ---------------------------------------------------------
  setChromeWidth: async (extra: number): Promise<void> => invoke('tabs_set_chrome_width', { extra }),
  hideViews: async (hidden: boolean): Promise<void> => invoke('tabs_hide_views', { hidden }),
  onViewsHidden: (cb: (hidden: boolean) => void): (() => void) =>
    on<boolean>('ui:views-hidden', cb),

  // ---- Proxy pool ---------------------------------------------------------
  listProxies: (): Promise<ProxyEntryView[]> => invoke<ProxyEntryView[]>('proxies_list'),
  importProxies: (text: string): Promise<ProxyImportResult> => invoke<ProxyImportResult>('proxies_import', { text }),
  /** Returns the refreshed list; the same update also arrives as an event. */
  updateProxy: (id: string, patch: ProxyPatch): Promise<ProxyEntryView[]> =>
    invoke<ProxyEntryView[]>('proxies_update', { id, patch }),
  /** Refused while an account holds or locks the entry (list comes back). */
  removeProxy: (id: string): Promise<ProxyRemoveResult> => invoke<ProxyRemoveResult>('proxies_remove', { id }),
  /** Pindahkan baris naik (-1) / turun (+1); urutan manual tersimpan di pool. */
  reorderProxy: (id: string, direction: -1 | 1): Promise<ProxyEntryView[]> =>
    invoke<ProxyEntryView[]>('proxies_reorder', { id, direction }),
  /** Save the pool to a JSON file the user picks (passwords in plain text). */
  exportProxiesJson: (): Promise<ProxyExportResult> => invoke<ProxyExportResult>('proxies_export_json'),
  /** Load a JSON pool file and merge it (entries arrive free and unprobed). */
  importProxiesJson: (): Promise<ProxyJsonImportResult> => invoke<ProxyJsonImportResult>('proxies_import_json'),
  /** Export skill buatan pengguna (`customSkills`) ke file JSON pilihan user. */
  exportSkillsJson: (): Promise<SkillExportResult> => invoke<SkillExportResult>('skills_export_json'),
  /** Impor skill dari file JSON lalu gabungkan ke `customSkills`. */
  importSkillsJson: (): Promise<SkillImportResult> => invoke<SkillImportResult>('skills_import_json'),
  probeProxy: (id: string): Promise<void> => invoke('proxies_probe_one', { id }),
  probeAllProxies: (): Promise<void> => invoke('proxies_probe_all'),
  cancelProxyProbes: (): Promise<void> => invoke('proxies_probe_cancel'),
  getProxyProbeStatus: (): Promise<ProxyProbeStatus> => invoke<ProxyProbeStatus>('proxies_probe_status'),
  onProxyProbeProgress: (cb: (status: ProxyProbeStatus) => void): (() => void) =>
    on<ProxyProbeStatus>('pool:probe-progress', cb),
  onProxyChanged: (cb: (entry: ProxyEntryView) => void): (() => void) =>
    on<ProxyEntryView>('pool:entry-changed', cb),
  /** Seluruh daftar pool diganti (mis. setelah restore backup). */
  onPoolReplaced: (cb: (entries: ProxyEntryView[]) => void): (() => void) =>
    on<ProxyEntryView[]>('pool:replaced', cb),

  // ---- Backup & restore ---------------------------------------------------
  /** Buat file `.musecorebackup` terenkripsi (dialog simpan native). */
  backupCreate: (password: string): Promise<BackupResult> =>
    invoke<BackupResult>('backup_create', { password }),
  /** Pilih file `.musecorebackup` (dialog buka native) + cek header tanpa password. */
  backupPickRestoreFile: (): Promise<BackupPickResult> =>
    invoke<BackupPickResult>('backup_pick_restore_file'),
  /** Pulihkan dari file `.musecorebackup` yang sudah dipilih. */
  backupRestore: (path: string, password: string): Promise<BackupResult> =>
    invoke<BackupResult>('backup_restore', { path, password }),
  /** Batalkan restore terakhir (kembalikan salinan undo). */
  backupUndo: (): Promise<BackupResult> => invoke<BackupResult>('backup_undo'),
  /** Apakah ada salinan undo dari restore terakhir. */
  backupUndoStatus: (): Promise<boolean> => invoke<boolean>('backup_undo_status'),
  /** Ekspor cadangan seragam HP<->PC (.mrbak format Android). */
  backupCreateMrbak: (password: string): Promise<BackupResult> =>
    invoke<BackupResult>('backup_create_mrbak', { password }),
  backupPickMrbakFile: (): Promise<BackupPickResult> =>
    invoke<BackupPickResult>('backup_pick_mrbak_file'),
  backupImportMrbak: (path: string, password: string, replace: boolean): Promise<BackupResult> =>
    invoke<BackupResult>('backup_import_mrbak', { path, password, replace }),
  /** Cek rilis GitHub terbaru; tidak mengirim data apa pun. */
  checkUpdate: (): Promise<{ ok: boolean; current: string; latest?: string | null; url?: string; updateAvailable?: boolean; reason?: string }> =>
    invoke('check_update'),

  // ---- VPS / SSH tunnel ---------------------------------------------------
  /** Whole VPS state (profiles without secrets + settings). */
  getVps: (): Promise<VpsState> => invoke<VpsState>('vps_list'),
  /**
   * Creates (no `id`) or updates a profile. A non-empty `secret` replaces the
   * stored password; omitting it keeps the stored one.
   */
  saveVps: (profile: VpsInput, secret?: string): Promise<VpsState> =>
    invoke<VpsState>('vps_save', { profile, secret: secret || null }),
  deleteVps: (id: string): Promise<VpsState> => invoke<VpsState>('vps_delete', { id }),
  selectVps: (id: string | null): Promise<VpsState> => invoke<VpsState>('vps_select', { id }),
  setVpsRequired: (enabled: boolean): Promise<VpsState> =>
    invoke<VpsState>('vps_set_required', { enabled }),
  setVpsAutoConnect: (enabled: boolean): Promise<VpsState> =>
    invoke<VpsState>('vps_set_auto_connect', { enabled }),
  clearVpsSecret: (id: string): Promise<VpsState> => invoke<VpsState>('vps_clear_secret', { id }),
  /** Native file dialog: path of the picked SSH private key, or null when canceled. */
  pickVpsKeyFile: (): Promise<string | null> => invoke<string | null>('vps_pick_key_file'),
  /** Native file dialog: imports a `.txt`/`.conf` VLESS/VMess link directly in Rust (`null` when canceled). */
  importVpsLinkFile: (
    mode: 'vless' | 'vmess',
    opts?: { id?: string | null; name?: string; negara?: string; localPort?: number }
  ): Promise<VpsState | null> =>
    invoke<VpsState | null>('vps_import_link_file', {
      mode,
      id: opts?.id ?? null,
      name: opts?.name ?? null,
      negara: opts?.negara ?? null,
      localPort: opts?.localPort ?? null
    }),
  /** Connects the (selected or given) profile; error message when it fails. */
  connectVps: (id?: string): Promise<VpsTunnelStatus> =>
    invoke<VpsTunnelStatus>('vps_connect', { id: id ?? null }),
  /**
   * Impor Webshare (fitur #2): API key dipakai sekali untuk mengambil proxy
   * pertama (+ kode negara opsional) lalu disimpan sebagai profil SOCKS5.
   * Mengembalikan state VPS terbaru; API key tidak pernah disimpan.
   */
  importVpsWebshare: (apiKey: string, country?: string): Promise<VpsState> =>
    invoke<VpsState>('vps_import_webshare', { apiKey, country: country || null }),
  disconnectVps: (id?: string): Promise<void> =>
    invoke('vps_disconnect', { id: id ?? null }),
  /** Disconnects one profile's tunnel (all when omitted). */
  disconnectVpsProfile: (id: string): Promise<void> => invoke('vps_disconnect', { id }),
  getVpsStatus: (id?: string): Promise<VpsTunnelStatus> =>
    invoke<VpsTunnelStatus>('vps_status', { id: id ?? null }),
  /** Live statuses of every VPS profile that has a runner. */
  getVpsStatuses: (): Promise<VpsTunnelStatus[]> => invoke<VpsTunnelStatus[]>('vps_statuses'),
  testVpsExitIp: (id?: string): Promise<VpsExitIpResult> =>
    invoke<VpsExitIpResult>('vps_test_exit_ip', { id: id ?? null }),
  /** Tries an SSH tunnel with the form values on a throwaway profile (no save). */
  testVpsConnectDraft: (profile: VpsInput, secret?: string): Promise<VpsTunnelStatus> =>
    invoke<VpsTunnelStatus>('vps_test_connect_draft', { profile, secret: secret || null }),
  /** Probe a SOCKS/HTTP profile straight from the form values (no tunnel yet). */
  testVpsExitIpDraft: (profile: VpsInput, secret?: string): Promise<VpsExitIpResult> =>
    invoke<VpsExitIpResult>('vps_test_exit_ip_draft', { profile, secret: secret || null }),
  /** Locks/unlocks a VPS profile like a pool entry; returns the new VPS state. */
  setVpsLock: (id: string, lock: boolean): Promise<VpsState> =>
    invoke<VpsState>('vps_set_lock', { id, lock }),
  /** Assigns a VPS profile to an account (or clears it with null). */
  assignAccountVps: (id: string, vpsId: string | null, lock: boolean): Promise<AssignVpsResult> =>
    invoke<AssignVpsResult>('accounts_assign_vps', { id, vpsId, lock }),
  answerVpsHostkey: (accept: boolean, profileId?: string): Promise<void> =>
    invoke('vps_answer_hostkey', { accept, profileId: profileId ?? null }),
  getPendingVpsHostkey: (): Promise<VpsHostkeyPrompt | null> =>
    invoke<VpsHostkeyPrompt | null>('vps_pending_hostkey'),
  getPendingVpsHostkeys: (): Promise<VpsHostkeyPrompt[]> =>
    invoke<VpsHostkeyPrompt[]>('vps_pending_hostkeys'),
  onVpsStatus: (cb: (status: VpsTunnelStatus) => void): (() => void) =>
    on<VpsTunnelStatus>('vps:status-changed', cb),
  /** VPS profiles changed outside a command (exit country auto-detected). */
  onVpsState: (cb: (state: VpsState) => void): (() => void) =>
    on<VpsState>('vps:state-changed', cb),
  onVpsHostkeyPrompt: (cb: (prompt: VpsHostkeyPrompt | null) => void): (() => void) =>
    on<VpsHostkeyPrompt | null>('vps:hostkey-prompt', cb),

  // ---- Tabs / split view --------------------------------------------------
  listTabs: (): Promise<TabsSnapshot> => invoke<TabsSnapshot>('tabs_list'),
  /** Opens (or focuses) the account's tab. */
  openTab: (accountId: string): Promise<string> => invoke<string>('tabs_open', { id: accountId }),
  /** "+" of the strip: one tab per account, so this focuses its tab. */
  newTabFor: (accountId: string): Promise<string | null> => invoke<string>('tabs_new', { accountId }),
  activateTab: (id: string): Promise<void> => invoke('tabs_activate', { id }),
  closeTab: (id: string): Promise<void> => invoke('tabs_close', { id }),
  closePanel: (tabId: string): Promise<void> => invoke('tabs_close_panel', { id: tabId }),
  /** Drag and drop in the strip. */
  reorderTab: (id: string, toIndex: number): Promise<void> => invoke('tabs_reorder', { id, toIndex }),
  /** Right-click "Reload": the page of that tab, on screen or not. */
  reloadTab: (id: string): Promise<void> => invoke('tabs_navigate', { id, action: 'reload' }),
  /** Right-click "Close Other Tabs": close all except this one. */
  closeOtherTabs: async (id: string): Promise<void> => {
    const snap = await invoke<TabsSnapshot>('tabs_list')
    // Sequential: each close updates the active tab and emits, like Electron's loop.
    for (const t of snap.tabs.filter(t => t.id !== id)) await invoke('tabs_close', { id: t.id })
  },
  /** Right-click "Close Tabs to Right": close all tabs after this one in strip order. */
  closeTabsToRight: async (id: string): Promise<void> => {
    const snap = await invoke<TabsSnapshot>('tabs_list')
    const idx = snap.tabs.findIndex(t => t.id === id)
    if (idx >= 0) {
      for (const t of snap.tabs.slice(idx + 1)) await invoke('tabs_close', { id: t.id })
    }
  },
  toggleSplit: (): Promise<boolean> => invoke<boolean>('tabs_toggle_split'),
  onTabsChanged: (cb: (snapshot: TabsSnapshot) => void): (() => void) => on<TabsSnapshot>('tabs:changed', cb),

  // ---- Tab context menu ---------------------------------------------------
  /** A second view of the same account (same profile), on the tab's own URL. */
  duplicateTab: (id: string): Promise<string | null> =>
    invoke<string | null>('tabs_duplicate', { id }).catch((err) => {
      console.error('tabs_duplicate failed:', err)
      return null
    }),

  // ---- Navigation inside a view -------------------------------------------
  /**
   * Back, forward, reload, home and the muse.ai ⇄ meta.ai switch run inside the
   * tab's own WebView2 (its session history, its login). The tab follows its
   * view: the strip/header says which tab, the strip order says which is the
   * content slot while split is off.
   */
  navigateTab: (id: string, action: NavAction): Promise<void> => navigateTab(id, action),
  /**
   * The tab a header button belongs to when it does not name one: the panel
   * asked for it (split view), else the active tab of the strip.
   */
  goBack: (): Promise<void> => invoke('tabs_go_back'),
  goForward: (): Promise<void> => invoke('tabs_go_forward'),
  reload: (): Promise<void> => invoke('tabs_reload'),
  toggleSite: (): Promise<void> => invoke('tabs_toggle_site'),
  /** Load a specific URL in the focused entry (address bar). */
  loadUrl: (url: string): Promise<void> => invoke('tabs_load_url', { url }),

  // ---- Events -------------------------------------------------------------
  onActiveChanged: (cb: (id: string | null) => void): (() => void) =>
    on<string | null>('accounts:active-changed', cb),
  onAccountChanged: (cb: (account: Account) => void): (() => void) =>
    on<Account>('accounts:changed', cb),
  onListChanged: (cb: (accounts: Account[]) => void): (() => void) =>
    on<Account[]>('accounts:list-changed', cb),
  /** Sidebar reloads the list itself; kept so the App wiring stays as it was. */
  refreshAccounts: (): Promise<Account[]> => invoke<Account[]>('accounts_list'),

  // ---- Updates (OFF) ------------------------------------------------------
  getUpdateStatus: (): Promise<UpdateStatus> => later(UPDATE_STATUS),
  checkForUpdates: (): Promise<UpdateStatus> => later(UPDATE_STATUS),
  installUpdate: async (): Promise<void> => undefined,
  onUpdateStatus: noEvent<UpdateStatus>(),

  // ---- Settings -----------------------------------------------------------
  getSettings: (): Promise<AppSettings> => invoke<AppSettings>('settings_get'),
  setSettings: (patch: Partial<AppSettings>): Promise<AppSettings> => invoke<AppSettings>('settings_set', { patch }),
  onSettingsChanged: (cb: (settings: AppSettings) => void): (() => void) =>
    on<AppSettings>('settings:changed', cb),
  /** Whether Musecore is registered to start with Windows (Run key). */
  getAutostart: (): Promise<boolean> => invoke<boolean>('autostart_get'),
  setAutostart: (enabled: boolean): Promise<boolean> => invoke<boolean>('autostart_set', { enabled })
}

export type MuseApi = typeof api

/** Installs `window.muse`; call once before rendering. */
export function installBridge(): void {
  ;(window as unknown as { muse: MuseApi }).muse = api
}
