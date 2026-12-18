/**
 * `window.muse` for the Tauri build.
 *
 * The React UI was written against the Electron preload API; this module keeps
 * that surface and implements it with Tauri commands/events, so the components
 * did not need rewriting. Features the Rust core does not have yet (tabs/split
 * view, account sleep, notifications, auto-update, JSON export through a file
 * dialog) are stubbed and say so honestly instead of pretending to work.
 */
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getVersion } from '@tauri-apps/api/app'
import type {
  Account,
  AccountInput,
  AppSettings,
  ChangeProxyResult,
  ConnectResult,
  ProxyEntryView,
  ProxyImportResult,
  ProxyPatch,
  ProxyProbeStatus,
  ProxyRemoveResult,
  TabsSnapshot,
  UpdateStatus
} from './types'

// ---------------------------------------------------------------------------
// Bridge for pieces that are not ported yet
// ---------------------------------------------------------------------------

/**
 * Where the Muse views begin inside the main window (CSS px). Every account is
 * a separate window for now, so the content area shows a hint instead.
 */
export const chromeWidth = { left: 260, top: 80 }

/** Auto-update is OFF for this build (decided for the Tauri version). */
const UPDATE_STATUS: UpdateStatus = {
  state: 'disabled',
  reason: 'Auto-update is off for the Tauri build.'
}

const EMPTY_TABS: TabsSnapshot = { tabs: [], panels: [], split: false }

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

/**
 * Navigation (back/forward/reload/site) belongs to the Muse view. Muse lives
 * in its own windows for now, so this acts on nothing inside the main window.
 */
async function navigate(_action: string): Promise<void> {
  // no-op: no Muse view in this window yet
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
  /** Opens (or focuses) the account's Muse window. `active` is UI state only. */
  showAccount: async (id: string): Promise<void> => {
    await invoke('accounts_open', { id })
    localStorage.setItem('musecore.active', id)
  },
  openInWindow: (id: string): Promise<void> => invoke('accounts_open_window', { id }),
  getActive: (): Promise<string | null> => later(localStorage.getItem('musecore.active')),
  /**
   * Sleep/wake belongs to the tab port (it freezes the Muse view). Not offered
   * in the sidebar for now, so these only keep the type surface.
   */
  sleepAccount: (id: string): Promise<Account | undefined> =>
    invoke<Account | null>('accounts_update', { id, patch: { asleep: true } }).then((a) => a ?? undefined),
  wakeAccount: (id: string): Promise<Account | undefined> =>
    invoke<Account | null>('accounts_update', { id, patch: { asleep: false } }).then((a) => a ?? undefined),
  getVersion: (): Promise<string> => getVersion(),
  openExternal: async (url: string): Promise<void> => {
    // The repository link is informational; opening a browser tab from here
    // arrives with the tray/notifications step (Tauri opener plugin).
    console.info('open external:', url)
  },

  // ---- Layout -------------------------------------------------------------
  /** Only used by the Micro-chrome (split view), which is not ported yet. */
  setChromeWidth: async (_extra: number): Promise<void> => undefined,
  hideViews: async (_hidden: boolean): Promise<void> => undefined,
  onViewsHidden: (_cb: (hidden: boolean) => void): (() => void) => () => undefined,

  // ---- Proxy pool ---------------------------------------------------------
  listProxies: (): Promise<ProxyEntryView[]> => invoke<ProxyEntryView[]>('proxies_list'),
  importProxies: (text: string): Promise<ProxyImportResult> => invoke<ProxyImportResult>('proxies_import', { text }),
  /** Returns the refreshed list; the same update also arrives as an event. */
  updateProxy: (id: string, patch: ProxyPatch): Promise<ProxyEntryView[]> =>
    invoke<ProxyEntryView[]>('proxies_update', { id, patch }),
  /** Refused while an account holds or locks the entry (list comes back). */
  removeProxy: (id: string): Promise<ProxyRemoveResult> => invoke<ProxyRemoveResult>('proxies_remove', { id }),
  /**
   * JSON export/import through a Windows file dialog arrives with the probe
   * step; until then the pool panel reports it as canceled.
   */
  exportProxiesJson: async (): Promise<{ ok: false; reason: 'canceled' }> => ({ ok: false, reason: 'canceled' }),
  importProxiesJson: async (): Promise<{ ok: false; reason: 'canceled' | 'invalid-json' }> => ({
    ok: false,
    reason: 'canceled'
  }),
  probeProxy: (id: string): Promise<void> => invoke('proxies_probe_one', { id }),
  probeAllProxies: (): Promise<void> => invoke('proxies_probe_all'),
  /** Probes run to completion once started: nothing to cancel yet. */
  cancelProxyProbes: async (): Promise<void> => undefined,
  /** Last bulk progress; `null` until the first probe finishes. */
  getProxyProbeStatus: (): Promise<ProxyProbeStatus | null> => later(null),
  onProxyProbeProgress: (cb: (status: ProxyProbeStatus) => void): (() => void) =>
    on<ProxyProbeStatus>('pool:probe-progress', cb),
  onProxyChanged: (cb: (entry: ProxyEntryView) => void): (() => void) =>
    on<ProxyEntryView>('pool:entry-changed', cb),

  // ---- Tabs (next step) ---------------------------------------------------
  /** Empty snapshot: Muse lives in its own windows until the tab port. */
  listTabs: (): Promise<TabsSnapshot> => later(EMPTY_TABS),
  activateTab: async (_id: string): Promise<void> => undefined,
  closeTab: async (_id: string): Promise<void> => undefined,
  closeOtherTabs: async (_id: string): Promise<void> => undefined,
  closeTabsToRight: async (_id: string): Promise<void> => undefined,
  closePanel: async (_tabId: string): Promise<void> => undefined,
  reorderTab: async (_id: string, _toIndex: number): Promise<void> => undefined,
  reloadTab: async (_id: string): Promise<void> => undefined,
  duplicateTab: async (_id: string): Promise<string | null> => null,
  newTabFor: async (_accountId: string): Promise<string | null> => null,
  toggleSplit: async (): Promise<boolean> => false,
  onTabsChanged: noEvent<TabsSnapshot>(),

  // ---- Navigation inside a view (next step) -------------------------------
  goBack: (): Promise<void> => navigate('back'),
  goForward: (): Promise<void> => navigate('forward'),
  reload: (): Promise<void> => navigate('reload'),
  rescan: (): Promise<void> => navigate('rescan'),
  toggleSite: (): Promise<void> => navigate('toggleSite'),

  // ---- Events -------------------------------------------------------------
  onActiveChanged: noEvent<string | null>(),
  onAccountChanged: noEvent<Account>(),
  onListChanged: noEvent<Account[]>(),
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
    on<AppSettings>('settings:changed', cb)
}

export type MuseApi = typeof api

/** Installs `window.muse`; call once before rendering. */
export function installBridge(): void {
  ;(window as unknown as { muse: MuseApi }).muse = api
}
