import { useCallback, useEffect, useState } from 'react'
import type { Account, AppSettings, ChangeProxyResult } from './types'
import { Sidebar } from './components/Sidebar'
import { ContentArea } from './components/ContentArea'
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

/**
 * Main window: accounts on the left, proxy pool / modals on top.
 *
 * Muse itself runs in a window of its own for each account (own profile, own
 * proxy route), so this window is the control panel. Tabs, split view and the
 * embedded Muse view arrive in the next step; until then the content area
 * shows which account is selected.
 */
export function App(): JSX.Element {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [activeId, setActiveId] = useState<string | null>(null)
  const [editingId, setEditingId] = useState<string | null>(null)
  const [del, setDel] = useState<DeleteState>(null)
  const [adding, setAdding] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  /** Connection popup + the account it is being set up for (created on open). */
  const [proxy, setProxy] = useState<{ accountId: string } | null>(null)
  const [poolOpen, setPoolOpen] = useState(false)
  const [appSettings, setAppSettings] = useState<AppSettings>(DEFAULT_SETTINGS)
  /** Header "Change IP": which account's connection popup is open. */
  const [changeIp, setChangeIp] = useState<string | null>(null)
  const t = getDict(appSettings.language)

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

  // Adding an account: it is created right away but stays invisible until the
  // connection popup is confirmed, so Muse never loads through the plain
  // connection before its proxy is chosen.
  const requestAdd = useCallback(async () => {
    if (adding || proxy) return
    setPoolOpen(false)
    setAdding(true)
    try {
      const account = await window.muse.addAccount()
      if (account) setProxy({ accountId: account.id })
    } finally {
      setAdding(false)
    }
  }, [adding, proxy])

  const handleShow = useCallback(async (id: string) => {
    // Opening an account leaves the proxy pool panel: the Muse window is the
    // thing the user asked for.
    setPoolOpen(false)
    await window.muse.showAccount(id)
    setActiveId(id)
  }, [])

  /** Next without proxy: the account becomes visible, then opens directly. */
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
    await refresh()
  }, [proxy, refresh])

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
      if (activeId === id) setActiveId(null)
      await refresh()
    }
  }, [del, refresh, activeId])

  const handleOpenWindow = useCallback(async (id: string) => {
    await window.muse.openInWindow(id)
  }, [])

  const changeAccount = changeIp ? (accounts.find((a) => a.id === changeIp) ?? null) : null

  const finishChangeIp = useCallback(
    async (res: ChangeProxyResult) => {
      setChangeIp(null)
      void res
      await refresh()
    },
    [refresh]
  )

  return (
    <I18nContext.Provider value={{ lang: appSettings.language, t }}>
      <div
        className={`app ${appSettings.sidebarHidden ? 'sidebar-collapsed' : ''} ${poolOpen && !appSettings.sidebarHidden ? 'pool-open' : ''}`}
      >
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
          onOpenProxyPool={() => setPoolOpen((v) => !v)}
        />

        {poolOpen ? <ProxyPoolPanel onClose={() => setPoolOpen(false)} accounts={accounts} /> : null}
        {/* Muse runs in its own windows for now: the content area holds a hint
            until the tab port puts the Muse view here. */}
        {!poolOpen ? (
          <ContentArea accounts={accounts} activeId={activeId} onChangeIp={setChangeIp} />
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
