import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { Account, AppSettings, ChangeProxyResult, TabsSnapshot } from './types'
import { Sidebar } from './components/Sidebar'
import { Toolbar } from './components/Toolbar'
import { TabBar } from './components/TabBar'
import { PanelHeaders } from './components/PanelHeaders'
import { ConfirmModal } from './components/ConfirmModal'
import { ProxySetupModal } from './components/ProxySetupModal'
import { ChangeProxyModal } from './components/ChangeProxyModal'
import { ProxyPoolPanel } from './components/ProxyPoolPanel'
import { SettingsModal } from './components/SettingsModal'
import { watchTheme } from './theme'
import { I18nContext } from './I18nContext'
import { getDict } from './i18n'

type DeleteState = { id: string; label: string } | null

const DEFAULT_SETTINGS: AppSettings = {
  notificationsEnabled: true,
  theme: 'dark',
  sidebarHidden: false,
  language: 'en'
}

const EMPTY_SNAPSHOT: TabsSnapshot = { tabs: [], panels: [], split: false }

/**
 * Main window: sidebar (accounts, pool, settings) plus the Muse view of the
 * selected account.
 */
export function App(): JSX.Element {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [editingId, setEditingId] = useState<string | null>(null)
  const [del, setDel] = useState<DeleteState>(null)
  const [adding] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  /** Connection popup + the account it is being set up for (created on open). */
  const [proxy, setProxy] = useState<{ accountId: string } | null>(null)
  const [poolOpen, setPoolOpen] = useState(false)
  const [appSettings, setAppSettings] = useState<AppSettings>(DEFAULT_SETTINGS)
  const [snap, setSnap] = useState<TabsSnapshot>(EMPTY_SNAPSHOT)
  /** Header "Change IP": which account's connection popup is open. */
  const [changeIp, setChangeIp] = useState<string | null>(null)
  const [activeId, setActiveId] = useState<string | null>(null)
  const t = getDict(appSettings.language)
  const { tabs, panels, split } = snap

  // Show the version in the window's title bar (Windows uses the HTML title).
  useEffect(() => {
    window.muse
      .getVersion()
      .then((v) => {
        if (v) document.title = `Musecore ${v}`
      })
      .catch(() => undefined)
  }, [])

  const refresh = useCallback(async () => {
    setAccounts(await window.muse.listAccounts())
    setActiveId(await window.muse.getActive())
  }, [])

  useEffect(() => {
    void refresh()
    window.muse.listTabs().then(setSnap).catch(() => undefined)
    const offActive = window.muse.onActiveChanged((id) => setActiveId(id))
    const offChanged = window.muse.onAccountChanged((account) => {
      setAccounts((prev) => prev.map((a) => (a.id === account.id ? account : a)))
    })
    // Keep the sidebar in sync whenever the main process changes the list
    // (add/remove from any source: UI, tray, another window, IPC).
    const offList = window.muse.onListChanged((list) => {
      setAccounts(list)
      window.muse.getActive().then(setActiveId).catch(() => undefined)
    })
    const offTabs = window.muse.onTabsChanged((s) => setSnap(s))
    return () => {
      offActive()
      offChanged()
      offList()
      offTabs()
    }
  }, [refresh])

  // Apply the saved theme on startup and keep it in sync when changed elsewhere.
  useEffect(() => {
    let off = watchTheme('dark')
    window.muse.getSettings().then((s) => {
      setAppSettings(s)
      off()
      off = watchTheme(s.theme)
    })
    const offSettings = window.muse.onSettingsChanged((s) => {
      setAppSettings(s)
      off()
      off = watchTheme(s.theme)
    })
    return () => {
      off()
      offSettings()
    }
  }, [])

  // The proxy pool panel owns the content area while open: the native Muse
  // views are parked (main process), and the renderer is brought above the
  // native layer so nothing can peek through.
  useEffect(() => {
    // Tauri `listen()` is async, unlike Electron's synchronous `ipcRenderer.on`;
    // keep the listener for the app's lifetime so no emit is missed on open.
    const off = window.muse.onViewsHidden((hidden) => {
      document.documentElement.classList.toggle('views-hidden', hidden)
    })
    return off
  }, [])

  useEffect(() => {
    window.muse.hideViews(poolOpen).catch(() => undefined)
  }, [poolOpen])

  // Adding an account: it is created right away but stays invisible until the
  // connection popup is confirmed, so Muse never loads through the plain
  // connection before its proxy is chosen. Nothing opens before that.
  const requestAdd = useCallback(async () => {
    if (proxy) return
    setPoolOpen(false)
    try {
      const account = await window.muse.addAccount()
      if (account) setProxy({ accountId: account.id })
    } catch {}
  }, [proxy])

  const handleShow = useCallback(
    async (id: string) => {
      // A sleeping account stays asleep until its card's sleep/wake button
      // wakes it: clicking the card does nothing.
      if (accounts.find((a) => a.id === id)?.asleep) return
      // Opening an account leaves the proxy pool panel: the Muse view is what
      // the user asked for.
      setPoolOpen(false)
      await window.muse.showAccount(id)
      setActiveId(id)
    },
    [accounts]
  )

  /** Next without proxy: the account becomes visible, then its tab opens. */
  const connectDirect = useCallback(async () => {
    const current = proxy
    if (!current) return
    setProxy(null)
    const res = await window.muse.connectAccount(current.accountId, null, false)
    if (!res.ok) return
    await refresh()
    await window.muse.showAccount(current.accountId)
    setActiveId(current.accountId)
  }, [proxy, refresh])

  /** Confirm: the account becomes visible, held by the chosen proxy (+ lock). */
  const connectProxy = useCallback(
    async (proxyId: string, lock: boolean) => {
      const current = proxy
      if (!current) return
      setProxy(null)
      const res = await window.muse.connectAccount(current.accountId, proxyId, lock)
      if (!res.ok) return
      await refresh()
      await window.muse.showAccount(current.accountId)
      setActiveId(current.accountId)
    },
    [proxy, refresh]
  )

  /**
   * Popup closed without a choice: the account was never listed and never
   * connected, so it is dropped here (no data to wipe, no trace left).
   */
  const cancelConnect = useCallback(async () => {
    const current = proxy
    if (!current) return
    setProxy(null)
    await window.muse.cancelAccount(current.accountId)
  }, [proxy])

  const startEdit = useCallback((id: string) => {
    setEditingId(id)
  }, [])

  const cancelEdit = useCallback(() => setEditingId(null), [])

  const commitEdit = useCallback(
    async (id: string, label: string) => {
      setEditingId(null)
      if (!label.trim()) return // empty -> keep previous name
      await window.muse.updateAccount(id, { label })
      await refresh()
    },
    [refresh]
  )

  const requestDelete = useCallback(
    (id: string) => {
      const account = accounts.find((a) => a.id === id)
      setDel({ id, label: account?.label ?? id })
    },
    [accounts]
  )

  const commitDelete = useCallback(async () => {
    if (!del) return
    const id = del.id
    // Close the dialog right away: waiting on the profile wipe can leave a
    // stale modal on screen.
    setDel(null)
    try {
      await window.muse.removeAccount(id)
    } finally {
      await refresh()
    }
  }, [del, refresh])

  const handleOpenWindow = useCallback(async (id: string) => {
    await window.muse.openInWindow(id)
  }, [])

  const toggleSleep = useCallback(
    async (id: string) => {
      const account = accounts.find((a) => a.id === id)
      if (!account) return
      if (account.asleep) await window.muse.wakeAccount(id)
      else await window.muse.sleepAccount(id)
    },
    [accounts]
  )

  const changeAccount = changeIp ? (accounts.find((a) => a.id === changeIp) ?? null) : null

  const finishChangeIp = useCallback(
    async (res: ChangeProxyResult) => {
      setChangeIp(null)
      void res
      await refresh()
    },
    [refresh]
  )

  const activateTab = useCallback((id: string) => {
    void window.muse.activateTab(id)
  }, [])

  const closeTab = useCallback((id: string) => {
    void window.muse.closeTab(id)
  }, [])

  const closePanel = useCallback((tabId: string) => {
    void window.muse.closePanel(tabId)
  }, [])

  const reorderTab = useCallback((id: string, toIndex: number) => {
    void window.muse.reorderTab(id, toIndex)
  }, [])

  const toggleSplit = useCallback(() => {
    window.muse.toggleSplit()
  }, [])

  // "+" opens a new tab for the account of the currently active tab.
  const newTab = useCallback(() => {
    const active = tabs.find((tab) => tab.active)
    if (active) window.muse.newTabFor(active.accountId)
  }, [tabs])

  const proxiedIds = useMemo(
    () => new Set(accounts.filter((a) => !!a.proxyId).map((a) => a.id)),
    [accounts]
  )

  const openChangeIp = useCallback((accountId: string) => setChangeIp(accountId), [])

  return (
    <I18nContext.Provider value={{ lang: appSettings.language, t }}>
      <div className={`app ${appSettings.sidebarHidden ? 'sidebar-collapsed' : ''} ${poolOpen && !appSettings.sidebarHidden ? 'pool-open' : ''}`}>
        <Sidebar
          accounts={accounts}
          activeId={activeId}
          editingId={editingId}
          adding={adding}
          onAdd={requestAdd}
          onShow={handleShow}
          onRemove={requestDelete}
          onStartEdit={startEdit}
          onCancelEdit={cancelEdit}
          onCommitEdit={commitEdit}
          onOpenWindow={handleOpenWindow}
          onOpenSettings={() => setSettingsOpen(true)}
          onToggleSleep={(id) => void toggleSleep(id)}
          onOpenProxyPool={() => setPoolOpen((v) => !v)}
        />

        {poolOpen && <ProxyPoolPanel onClose={() => setPoolOpen(false)} accounts={accounts} />}
        {accounts.length > 0 ? (
          <Toolbar
            settings={appSettings}
            onToggleSidebar={() => window.muse.setSettings({ sidebarHidden: !appSettings.sidebarHidden })}
            split={split}
            canSplit={tabs.length > 1}
            onToggleSplit={toggleSplit}
          />
        ) : null}
        {split && panels.length > 0 ? (
          <PanelHeaders
            panels={panels}
            onClosePanel={closePanel}
            onChangeIp={openChangeIp}
            proxied={proxiedIds}
          />
        ) : null}
        {!split && tabs.length > 0 ? (
          <TabBar
            tabs={tabs}
            onActivate={activateTab}
            onClose={closeTab}
            onNew={newTab}
            onReorder={reorderTab}
            onChangeIp={openChangeIp}
            proxied={proxiedIds}
          />
        ) : null}

        {del && (
          <ConfirmModal
            title={t.removeTitle(del.label)}
            message={t.removeMessage}
            confirmLabel={t.removeConfirm}
            cancelLabel={t.cancel}
            onConfirm={commitDelete}
            onCancel={() => setDel(null)}
          />
        )}

        {proxy && (
          <ProxySetupModal
            onClose={() => void cancelConnect()}
            onDirect={() => void connectDirect()}
            onConfirm={(id, lock) => void connectProxy(id, lock)}
          />
        )}

        {changeAccount && (
          <ChangeProxyModal
            accountId={changeAccount.id}
            currentProxyId={changeAccount.proxyId ?? null}
            onClose={() => setChangeIp(null)}
            onDone={(res) => void finishChangeIp(res)}
          />
        )}

        {settingsOpen && <SettingsModal onClose={() => setSettingsOpen(false)} />}
      </div>
    </I18nContext.Provider>
  )
}
