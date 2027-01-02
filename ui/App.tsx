import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type {
  Account,
  AppSettings,
  ChangeProxyResult,
  TabsSnapshot,
  TimezoneOption,
  TimezonesResult,
  ViewVpsRoute,
  VpsHostkeyPrompt,
  VpsState,
  VpsTunnelStatus
} from './types'
import { FocusRail, FocusTopBar } from './components/FocusRail'
import { TabBar } from './components/TabBar'
import { PanelHeaders } from './components/PanelHeaders'
import { ConfirmModal } from './components/ConfirmModal'
import { ProxySetupModal } from './components/ProxySetupModal'
import { ChangeProxyModal } from './components/ChangeProxyModal'
import { ProxyPoolPanel } from './components/ProxyPoolPanel'
import { SettingsModal } from './components/SettingsModal'
import { BackupModal } from './components/BackupModal'
import { VpsGateBanner } from './components/VpsGateBanner'
import { VpsPanel } from './components/VpsPanel'
import { HostkeyModal } from './components/HostkeyModal'
import { SlotPanel } from './components/SlotPanel'
import { SessionMonitorPanel } from './components/SessionMonitorPanel'
import { SkillPanel } from './components/SkillPanel'
import { McpPanel } from './components/McpPanel'
import { RouteCheckModal } from './components/RouteCheckModal'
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
  const [del, setDel] = useState<DeleteState>(null)
  const [adding] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [focusOverlay, setFocusOverlay] = useState(false)
  /** Popup Backup & restore (hamburger menu). */
  const [backupOpen, setBackupOpen] = useState(false)
  /** Connection popup + the account it is being set up for (created on open). */
  const [proxy, setProxy] = useState<{ accountId: string; reconnect?: boolean } | null>(null)
  const [poolOpen, setPoolOpen] = useState(false)
  /** VPS screen panel (docked like the proxy pool). */
  const [vpsOpen, setVpsOpen] = useState(false)
  /** Slot akun screen (fitur #3), docked like the proxy pool. */
  const [slotOpen, setSlotOpen] = useState(false)
  /** Monitor sesi screen (fitur #4), docked like the proxy pool. */
  const [monitorOpen, setMonitorOpen] = useState(false)
  /** Account to open in the slot detail when jumping from the monitor. */
  const [slotFocusId, setSlotFocusId] = useState<string | null>(null)
  /** Tab "Skill": katalog prompt, docked like the proxy pool. */
  const [skillOpen, setSkillOpen] = useState(false)
  const [mcpOpen, setMcpOpen] = useState(false)
  /** Skill "Kirim" yang menunggu akunnya terbuka (diisi setelah route check). */
  const pendingSkillRef = useRef<{ accountId: string; text: string } | null>(null)
  /** Pesan singkat di atas konten (gagal tempel skill ke chat Muse). */
  const [appNote, setAppNote] = useState<string | null>(null)
  const appNoteTimer = useRef<number | null>(null)
  /** Akun yang barusan ditolak gate "Wajib lewat VPS" (banner tetap muncul untuknya). */
  const [blockedAttemptId, setBlockedAttemptId] = useState<string | null>(null)
  /** Account ids with a standalone Muse window open (block slot delete). */
  const [openWindowIds, setOpenWindowIds] = useState<string[]>([])
  const [appSettings, setAppSettings] = useState<AppSettings>(DEFAULT_SETTINGS)
  const [snap, setSnap] = useState<TabsSnapshot>(EMPTY_SNAPSHOT)
  /** Header "Change IP": which account's connection popup is open. */
  const [changeIp, setChangeIp] = useState<string | null>(null)
  /** Pre-entry route check: account whose Muse is waiting for IP/location/timezone confirmation. */
  const [routeCheck, setRouteCheck] = useState<string | null>(null)
  /** Accounts already confirmed this session (their Muse opens straight away). */
  const [routeConfirmed, setRouteConfirmed] = useState<Set<string>>(() => new Set())
  const [activeId, setActiveId] = useState<string | null>(null)
  /** VPS profiles + "Wajib lewat VPS" (`vps.json`). */
  const [vps, setVps] = useState<VpsState>({ profiles: [], selected: null, required: false, autoConnect: false })
  const [vpsHostkey, setVpsHostkey] = useState<VpsHostkeyPrompt | null>(null)
  const [vpsBusy, setVpsBusy] = useState(false)
  const [vpsError, setVpsError] = useState<string | null>(null)
  /** Live tunnel status per VPS profile (`profileId -> status`); missing = off. */
  const [vpsStatuses, setVpsStatuses] = useState<Record<string, VpsTunnelStatus>>({})
  /** "World time": dropdown options + effective/auto/explicit timezone per account. */
  const [tzOptions, setTzOptions] = useState<TimezoneOption[]>([])
  const [tzInfo, setTzInfo] = useState<TimezonesResult>({ options: [], effective: {}, explicit: {}, auto: {}, localeOptions: [], localeEffective: {}, localeAuto: {} })
  const t = getDict(appSettings.language)
  /** Bahasa terbaru untuk callback async (pesan error tetap ikut bahasa aktif). */
  const appSettingsRef = useRef(appSettings)
  appSettingsRef.current = appSettings
  const { tabs, panels, split } = snap

  // Show the version in the window's title bar (Windows uses the HTML title).
  useEffect(() => {
    window.muse
      .getVersion()
      .then((v) => {
        if (v) document.title = `MuseRoom ${v}`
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

  /** Re-reads the timezone options and per-account effective/auto zones. */
  const refreshTimezones = useCallback(() => {
    window.muse
      .getTimezones()
      .then((res) => {
        setTzInfo(res)
        if (res.options.length) setTzOptions(res.options)
      })
      .catch(() => undefined)
  }, [])

  /** Re-reads every profile's live tunnel status (after connect/disconnect). */
  const refreshVpsStatuses = useCallback(() => {
    window.muse
      .getVpsStatuses()
      .then((list) => {
        const next: Record<string, VpsTunnelStatus> = {}
        for (const st of list) {
          if (st.profileId) next[st.profileId] = st
        }
        setVpsStatuses(next)
      })
      .catch(() => undefined)
  }, [])

  // VPS gate: an account tied to a VPS profile is blocked while `required` is
  // on and that profile's tunnel is offline. The banner names the profile and
  // connects it in place.
  useEffect(() => {
    const syncVps = (): void => {
      window.muse.getVps().then(setVps).catch(() => undefined)
      refreshVpsStatuses()
      window.muse.getPendingVpsHostkey().then(setVpsHostkey).catch(() => undefined)
    }
    syncVps()
    const offStatus = window.muse.onVpsStatus((status) => {
      const id = status.profileId
      if (!id) return
      setVpsStatuses((prev) => ({ ...prev, [id]: status }))
      if (status.state === 'online') setVpsError(null)
      // Tunnel online/offline can flip the route country (VPS country vs pool).
      refreshTimezones()
    })
    const offPrompt = window.muse.onVpsHostkeyPrompt((prompt) => setVpsHostkey(prompt))
    // Exit country auto-detected once a tunnel is online: refresh profiles and
    // the accounts' automatic timezone.
    const offState = window.muse.onVpsState((state) => {
      setVps(state)
      refreshTimezones()
    })
    return () => {
      offStatus()
      offPrompt()
      offState()
    }
  }, [refreshVpsStatuses])

  // "World time" options + per-account zones: reload when the account list
  // changes (new account, proxy/VPS binding, country tag) or a VPS profile is
  // saved.
  useEffect(() => {
    refreshTimezones()
  }, [refreshTimezones, accounts, vps])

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
    // The native Muse views are parked while any docked renderer panel (proxy
    // pool or VPS/Accounts screen) owns the content area, AND while a dialog
    // centered over the content area is open (connection popup, Change IP,
    // confirm dialogs, SSH fingerprint). Otherwise the native WebView2 child
    // window paints over the modal and it is only seen when a docked panel
    // happens to be open.
    const modalOverContent =
      !!proxy ||
      !!changeIp ||
      !!del ||
      !!vpsHostkey ||
      !!routeCheck ||
      settingsOpen ||
      backupOpen
    window.muse
      .hideViews(poolOpen || vpsOpen || slotOpen || monitorOpen || skillOpen || mcpOpen || modalOverContent || focusOverlay)
      .catch(() => undefined)
  }, [poolOpen, vpsOpen, slotOpen, monitorOpen, skillOpen, mcpOpen, proxy, changeIp, del, vpsHostkey, routeCheck, settingsOpen, backupOpen, focusOverlay])

  // Refresh which accounts have an open standalone Muse window whenever the
  // panel is open or tabs change (the slot detail blocks deleting those).
  useEffect(() => {
    if (!slotOpen) return
    const sync = (): void => {
      window.muse.openAccountIds().then(setOpenWindowIds).catch(() => undefined)
    }
    sync()
    const off = window.muse.onTabsChanged(() => sync())
    const timer = window.setInterval(sync, 2000)
    return () => {
      off()
      window.clearInterval(timer)
    }
  }, [slotOpen, tabs.length])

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

  const flashAppNote = useCallback((text: string) => {
    setAppNote(text)
    if (appNoteTimer.current) window.clearTimeout(appNoteTimer.current)
    appNoteTimer.current = window.setTimeout(() => setAppNote(null), 4200)
  }, [])

  // Link eksternal dari chat dibuka di browser default (backend); beri tahu user.
  useEffect(() => {
    const offOk = window.muse.onLinkOpenedExternal((host) =>
      flashAppNote(getDict(appSettingsRef.current.language).linkOpenedExternal(host))
    )
    const offErr = window.muse.onLinkOpenFailed((host) =>
      flashAppNote(getDict(appSettingsRef.current.language).linkOpenFailed(host))
    )
    return () => { offOk(); offErr() }
  }, [flashAppNote])

  /** Opens the account's Muse tab (already route-checked or confirmed). */
  const openAccountNow = useCallback(
    async (id: string) => {
      setPoolOpen(false)
      setSlotOpen(false)
      setMonitorOpen(false)
      setVpsOpen(false)
      setSkillOpen(false)
      setMcpOpen(false)
      try {
        await window.muse.showAccount(id)
      } catch (err) {
        // "Wajib lewat VPS": the core refused (tunnel offline); show the
        // banner for this account so the user knows why and can connect VPS.
        console.warn('accounts_show refused:', err)
        // Core gate message: "Mode wajib VPS aktif. Profil VPS: <name>."
        if (String(err).includes('Mode wajib VPS')) setBlockedAttemptId(id)
        pendingSkillRef.current = null
        return
      }
      setActiveId(id)
      setBlockedAttemptId(null)
      // Skill "Kirim": tempel ke kotak chat Muse akun ini (Enter tetap manual).
      const pending = pendingSkillRef.current
      if (pending && pending.accountId === id) {
        pendingSkillRef.current = null
        const tNow = getDict(appSettingsRef.current.language)
        window.muse.prefillSkill(id, pending.text).catch(() => flashAppNote(tNow.skillSendFail))
      }
    },
    [flashAppNote]
  )

  const handleShow = useCallback(
    async (id: string) => {
      // Klik akun tidur di dock = bangunkan, lalu lanjut alur buka normal
      // (gate VPS / route check tetap berlaku seperti akun bangun).
      let account = accounts.find((a) => a.id === id)
      if (account?.asleep) {
        await window.muse.wakeAccount(id)
        account = { ...account, asleep: false }
        void refresh()
      }
      // Logged out from Muse: offer the connection popup (proxy pool / VPS)
      // again like a new account, so the login page never opens on the old
      // route; after connecting it opens on the newly picked route.
      if (account && account.siap && !account.loggedIn) {
        setPoolOpen(false)
        setSlotOpen(false)
        setMonitorOpen(false)
        setVpsOpen(false)
        setSkillOpen(false)
      setMcpOpen(false)
        setProxy({ accountId: id, reconnect: true })
        return
      }
      // Per-account gate "Wajib lewat VPS": blocked accounts get the banner, not
      // a route check for a tunnel that is down.
      if (account && vps.required && account.vpsId && vpsStatuses[account.vpsId]?.state !== 'online') {
        await openAccountNow(id)
        return
      }
      // Already open in a tab: just focus it (no new network path).
      if (tabs.some((tab) => tab.accountId === id)) {
        await openAccountNow(id)
        return
      }
      // First open this session: confirm exit IP / location / timezone first,
      // except when auto-connect VPS is on and this account is bound to a VPS
      // profile (the route was already confirmed when the profile was chosen;
      // reopening the app should go straight in).
      const autoVps = vps.autoConnect && !!account?.vpsId
      if (account && !routeConfirmed.has(id) && !autoVps) {
        setPoolOpen(false)
        setSlotOpen(false)
        setMonitorOpen(false)
        setVpsOpen(false)
        setSkillOpen(false)
      setMcpOpen(false)
        setRouteCheck(id)
        return
      }
      // Reaches here only when the route was already confirmed above.
      if (autoVps) {
        setRouteConfirmed((prev) => {
          if (prev.has(id)) return prev
          const next = new Set(prev)
          next.add(id)
          return next
        })
      }
      await openAccountNow(id)
    },
    [accounts, tabs, vps.required, vpsStatuses, vps.autoConnect, routeConfirmed, openAccountNow, refresh]
  )

  /** Sembunyi/tampil dock akun; persisten lewat setting sidebarHidden. */
  const toggleDock = useCallback(() => {
    const next = !appSettingsRef.current.sidebarHidden
    setAppSettings((prev) => ({ ...prev, sidebarHidden: next }))
    window.muse.setSettings({ sidebarHidden: next }).then(setAppSettings).catch(() => undefined)
  }, [])

  // Satu Fokus keyboard: Ctrl+B dock, Escape tutup panel drawer teratas,
  // angka 1-9 pindah akun (tanpa modifier, tanpa panel/modal terbuka).
  useEffect(() => {
    const panelOpen = poolOpen || vpsOpen || slotOpen || monitorOpen || skillOpen || mcpOpen
    const modalOpen = !!proxy || !!changeIp || !!del || !!vpsHostkey || !!routeCheck || settingsOpen || backupOpen
    const onKey = (e: KeyboardEvent): void => {
      const el = e.target as HTMLElement | null
      const typing = !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'b') {
        if (typing) return
        e.preventDefault()
        toggleDock()
        return
      }
      if (e.key === 'Escape') {
        // Menu/popover topbar dan modal menangani Escape-nya sendiri.
        if (focusOverlay || modalOpen || !panelOpen) return
        setPoolOpen(false)
        setVpsOpen(false)
        setSlotOpen(false)
        setMonitorOpen(false)
        setSkillOpen(false)
      setMcpOpen(false)
        document.getElementById('focus-menu-btn')?.focus()
        return
      }
      if (typing || e.ctrlKey || e.altKey || e.metaKey || panelOpen || modalOpen || focusOverlay) return
      const n = Number(e.key)
      if (!Number.isInteger(n) || n < 1 || n > 9) return
      const target = accounts.filter((a) => a.siap)[n - 1]
      if (target) void handleShow(target.id)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [accounts, handleShow, toggleDock, poolOpen, vpsOpen, slotOpen, monitorOpen, skillOpen, mcpOpen, proxy, changeIp, del, vpsHostkey, routeCheck, settingsOpen, backupOpen, focusOverlay])

  /** Route check confirmed: remember it for the session and open the account. */
  const confirmRoute = useCallback(
    (id: string) => {
      setRouteConfirmed((prev) => {
        const next = new Set(prev)
        next.add(id)
        return next
      })
      void openAccountNow(id)
    },
    [openAccountNow]
  )

  /**
   * Skill "Kirim": pilih akun -> tutup panel Skill, buka tab Muse akun itu
   * (alur normal: gate VPS / route check), lalu tempel teks ke kotak chat.
   * Teks disimpan dulu supaya tetap jalan setelah route check dikonfirmasi.
   */
  const sendSkillToAccount = useCallback(
    (accountId: string, text: string) => {
      const account = accounts.find((a) => a.id === accountId)
      if (!account || account.asleep || !account.loggedIn) return
      pendingSkillRef.current = { accountId, text }
      void handleShow(accountId)
    },
    [accounts, handleShow]
  )

  /** Next without proxy: the account becomes visible, then its tab opens. */
  const connectDirect = useCallback(async () => {
    const current = proxy
    if (!current) return
    setProxy(null)
    // Reconnect: keep the account confirmed and only switch its route to
    // direct (accounts_connect would also work, but the reconnect path uses
    // the same probe/rollback as Change IP).
    const res = current.reconnect
      ? await window.muse.changeAccountProxy(current.accountId, null, false)
      : await window.muse.connectAccount(current.accountId, null, false)
    if (!res.ok) return
    await refresh()
    setSlotOpen(false)
    setMonitorOpen(false)
    setSkillOpen(false)
      setMcpOpen(false)
    setRouteConfirmed((prev) => new Set(prev).add(current.accountId))
    await window.muse.showAccount(current.accountId)
    setActiveId(current.accountId)
  }, [proxy, refresh])

  /** Confirm: the account becomes visible, held by the chosen proxy (+ lock). */
  const connectProxy = useCallback(
    async (proxyId: string, lock: boolean) => {
      const current = proxy
      if (!current) return
      setProxy(null)
      // Reconnect: the account is already confirmed; only its route changes
      // (accounts_change_proxy also probes the new entry and rolls back when
      // it does not answer).
      const res = current.reconnect
        ? await window.muse.changeAccountProxy(current.accountId, proxyId, lock)
        : await window.muse.connectAccount(current.accountId, proxyId, lock)
      if (!res.ok) {
        if (current.reconnect) {
          const tt = getDict(appSettingsRef.current.language)
          const reason = 'reason' in res ? res.reason : ''
          flashAppNote(
            reason === 'held'
              ? tt.popupHeld
              : reason === 'unreachable'
                ? tt.changeIpFailed
                : tt.changeIpMissing
          )
        }
        return
      }
      await refresh()
      setSlotOpen(false)
      setMonitorOpen(false)
      setSkillOpen(false)
      setMcpOpen(false)
      setRouteConfirmed((prev) => new Set(prev).add(current.accountId))
      await window.muse.showAccount(current.accountId)
      setActiveId(current.accountId)
    },
    [proxy, refresh, flashAppNote]
  )

  /**
   * Popup closed without a choice: an unconfirmed account was never listed and
   * never connected, so it is dropped here (no data to wipe, no trace left).
   * A logged-out reconnect only closes the popup; the account stays.
   */
  const cancelConnect = useCallback(async () => {
    const current = proxy
    if (!current) return
    setProxy(null)
    if (!current.reconnect) await window.muse.cancelAccount(current.accountId)
  }, [proxy])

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
    // Close the dialog and drop the card right away: closing the account's
    // WebView2 views and wiping its profile can take a moment, and waiting for
    // that made the card look like it was not deleted (needed a second click).
    setDel(null)
    setAccounts((prev) => prev.filter((a) => a.id !== id))
    setActiveId((prev) => (prev === id ? null : prev))
    setRouteConfirmed((prev) => {
      if (!prev.has(id)) return prev
      const next = new Set(prev)
      next.delete(id)
      return next
    })
    try {
      await window.muse.removeAccount(id)
    } catch (err) {
      // The optimistic removal above must not hide a failed delete.
      console.warn('removeAccount failed:', err)
      flashAppNote(getDict(appSettingsRef.current.language).removeFailed)
    } finally {
      await refresh()
    }
  }, [del, refresh, flashAppNote])

  const handleOpenWindow = useCallback(async (id: string) => {
    const account = accounts.find((a) => a.id === id)
    const autoVps = vps.autoConnect && !!account?.vpsId
    if (account && !routeConfirmed.has(id) && !autoVps && !(vps.required && account.vpsId && vpsStatuses[account.vpsId]?.state !== 'online')) {
      setRouteCheck(id)
      return
    }
    if (account && !routeConfirmed.has(id)) {
      setRouteConfirmed((prev) => new Set(prev).add(id))
    }
    await window.muse.openInWindow(id)
  }, [accounts, routeConfirmed, vps.required, vpsStatuses, vps.autoConnect])

  const toggleSleep = useCallback(
    async (id: string) => {
      const account = accounts.find((a) => a.id === id)
      if (!account) return
      if (account.asleep) await window.muse.wakeAccount(id)
      else await window.muse.sleepAccount(id)
      await refresh()
    },
    [accounts, refresh]
  )

  const commitEdit = useCallback(
    async (id: string, label: string) => {
      if (!label.trim()) return
      await window.muse.updateAccount(id, { label })
      await refresh()
    },
    [refresh]
  )

  const changeAccount = changeIp ? (accounts.find((a) => a.id === changeIp) ?? null) : null

  const finishChangeIp = useCallback(
    async (res: ChangeProxyResult) => {
      // Route changed: ask for the IP/location/timezone confirmation again the
      // next time this account's Muse is opened.
      if (changeIp) {
        const id = changeIp
        setRouteConfirmed((prev) => {
          const next = new Set(prev)
          next.delete(id)
          return next
        })
      }
      setChangeIp(null)
      void res
      await refresh()
      // Show the result right away: the route check dialog re-reads the exit
      // IP / location / timezone through the new route (and offers Open Muse).
      if (changeIp) setRouteCheck(changeIp)
    },
    [refresh, changeIp]
  )

  /** "Change IP" from the route check: open the connection popup for that account. */
  const changeRouteFromCheck = useCallback(
    (id: string) => {
      setRouteCheck(null)
      setChangeIp(id)
    },
    []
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

  const isProfileOnline = useCallback(
    (id: string | null | undefined): boolean => !!id && vpsStatuses[id]?.state === 'online',
    [vpsStatuses]
  )

  /** Accounts blocked right now: bound to a VPS profile whose tunnel is offline. */
  const blockedAccounts = useMemo(() => {
    if (!vps.required) return []
    return accounts.filter(
      (a) => a.vpsId && a.siap && vps.profiles.some((p) => p.id === a.vpsId) && !isProfileOnline(a.vpsId)
    )
  }, [vps.required, vps.profiles, accounts, isProfileOnline])

  /**
   * Banner "Wajib lewat VPS" only covers the content area for the account the
   * user is actually looking at (active tab/account); an unrelated blocked
   * account must not block another account that routes through the pool/direct.
   */
  const activeBlockedAccount = useMemo(() => {
    if (blockedAccounts.length === 0) return null
    const focusedId = activeId ?? tabs.find((tab) => tab.active)?.accountId ?? null
    const candidate =
      (blockedAttemptId && blockedAccounts.find((a) => a.id === blockedAttemptId)) ||
      (focusedId && blockedAccounts.find((a) => a.id === focusedId)) ||
      null
    return candidate
  }, [blockedAccounts, activeId, tabs, blockedAttemptId])

  // Pindah ke akun/tab lain: banner percobaan akun terblokir sebelumnya tidak
  // boleh menutupi konten akun yang sekarang aktif.
  const prevActiveRef = useRef<string | null>(null)
  useEffect(() => {
    const prev = prevActiveRef.current
    prevActiveRef.current = activeId
    if (prev !== activeId) setBlockedAttemptId((cur) => (cur && cur !== activeId ? null : cur))
  }, [activeId])

  /** Banner button: connects the active blocked account's VPS profile. */
  const connectBlockedNow = useCallback(async () => {
    if (vpsBusy) return
    const target = activeBlockedAccount
    if (!target?.vpsId) return
    setVpsBusy(true)
    setVpsError(null)
    try {
      await window.muse.connectVps(target.vpsId)
      refreshVpsStatuses()
      window.muse.getVps().then(setVps).catch(() => undefined)
    } catch (err) {
      setVpsError(String(err))
      refreshVpsStatuses()
    } finally {
      setVpsBusy(false)
    }
  }, [vpsBusy, activeBlockedAccount, refreshVpsStatuses])

  /** Host-key dialog: trust (`yes`) or refuse (`no`, the core disconnects). */
  const answerHostkey = useCallback(
    async (accept: boolean) => {
      try {
        await window.muse.answerVpsHostkey(accept, vpsHostkey?.profileId)
      } catch {
        // The prompt may have timed out in ssh already; the status event covers it.
      }
      setVpsHostkey(null)
    },
    [vpsHostkey]
  )

  /** VPS route of one account right now (online profile bound to it, or null). */
  const vpsRouteFor = useCallback(
    (accountId: string): ViewVpsRoute | null => {
      const account = accounts.find((a) => a.id === accountId)
      if (!account?.vpsId) return null
      const st = vpsStatuses[account.vpsId]
      if (!st || st.state !== 'online') return null
      const profile = vps.profiles.find((p) => p.id === account.vpsId) ?? null
      return { host: st.host ?? profile?.host ?? null, name: profile?.name ?? null }
    },
    [accounts, vpsStatuses, vps.profiles]
  )

  /** Which accounts currently have a live per-account tunnel (for settings). */
  const vpsOnlineFor = useMemo(() => {
    const map: Record<string, boolean> = {}
    for (const a of accounts) {
      map[a.id] = isProfileOnline(a.vpsId)
    }
    return map
  }, [accounts, isProfileOnline])

  const togglePool = useCallback(() => {
    setVpsOpen(false)
    setSlotOpen(false)
    setMonitorOpen(false)
    setSkillOpen(false)
      setMcpOpen(false)
    setPoolOpen((v) => !v)
  }, [])

  /** Opens the VPS screen from the gate banner. */
  const toggleVps = useCallback(() => {
    setPoolOpen(false)
    setSlotOpen(false)
    setMonitorOpen(false)
    setSkillOpen(false)
      setMcpOpen(false)
    setVpsOpen((v) => !v)
  }, [])

  /** Slot akun screen (fitur #3), docked like the proxy pool/VPS. */
  const toggleSlot = useCallback(() => {
    setPoolOpen(false)
    setVpsOpen(false)
    setMonitorOpen(false)
    setSkillOpen(false)
      setMcpOpen(false)
    setSlotFocusId(null)
    setSlotOpen((v) => !v)
  }, [])

  /** Monitor sesi screen (fitur #4), docked like the proxy pool/VPS. */
  const toggleMonitor = useCallback(() => {
    setPoolOpen(false)
    setVpsOpen(false)
    setSlotOpen(false)
    setSkillOpen(false)
      setMcpOpen(false)
    setMonitorOpen((v) => !v)
  }, [])

  /** Tab "Skill" (katalog prompt), docked like the other panels. */
  const toggleSkill = useCallback(() => {
    setPoolOpen(false)
    setVpsOpen(false)
    setSlotOpen(false)
    setMonitorOpen(false)
    setSkillOpen((v) => !v)
  }, [])

  /** Panel MCP & konektor, docked like the other panels. */
  const toggleMcp = useCallback(() => {
    setPoolOpen(false)
    setVpsOpen(false)
    setSlotOpen(false)
    setMonitorOpen(false)
    setSkillOpen(false)
    setMcpOpen((v) => !v)
  }, [])

  return (
    <I18nContext.Provider value={{ lang: appSettings.language, t }}>
      <div className={`app ${appSettings.sidebarHidden ? 'sidebar-collapsed' : ''} ${poolOpen && !appSettings.sidebarHidden ? 'pool-open' : ''}`}>
        <FocusRail
          accounts={accounts}
          activeId={activeId}
          onShow={(id) => void handleShow(id)}
          onAdd={() => void requestAdd()}
        />

        {poolOpen && <ProxyPoolPanel onClose={() => setPoolOpen(false)} accounts={accounts} />}
        {slotOpen && (
          <SlotPanel
            accounts={accounts}
            openIds={new Set([...openWindowIds, ...tabs.map((tab) => tab.accountId)])}
            focusId={slotFocusId}
            onFocusConsumed={() => setSlotFocusId(null)}
            onAccounts={setAccounts}
            onAdd={() => void requestAdd()}
            adding={adding}
            activeId={activeId}
            onShow={(id) => {
              void handleShow(id)
            }}
            onOpenWindow={(id) => void handleOpenWindow(id)}
            onRemove={(id) => requestDelete(id)}
            onToggleSleep={(id) => void toggleSleep(id)}
            onCommitEdit={(id, label) => void commitEdit(id, label)}
            vps={vps}
            vpsStatuses={vpsStatuses}
            onVps={setVps}
            onVpsStatuses={refreshVpsStatuses}
            tzOptions={tzOptions}
            tzAuto={tzInfo.auto}
            localeOptions={tzInfo.localeOptions}
            localeAuto={tzInfo.localeAuto}
            localeEffective={tzInfo.localeEffective}
            onClose={() => setSlotOpen(false)}
          />
        )}
        {monitorOpen && (
          <SessionMonitorPanel
            accounts={accounts}
            onAccounts={setAccounts}
            onOpen={(id) => {
              setMonitorOpen(false)
              void handleShow(id)
            }}
            onDetail={(id) => {
              setMonitorOpen(false)
              setSlotFocusId(id)
              setSlotOpen(true)
            }}
            onClose={() => setMonitorOpen(false)}
          />
        )}
        {vpsOpen && (
          <VpsPanel
            vps={vps}
            statuses={vpsStatuses}
            accounts={accounts}
            onVps={setVps}
            onStatuses={refreshVpsStatuses}
            onClose={() => setVpsOpen(false)}
          />
        )}
        {skillOpen && (
          <SkillPanel
            onClose={() => setSkillOpen(false)}
            accounts={accounts}
            onSendToAccount={sendSkillToAccount}
          />
        )}
        {mcpOpen && (
          <McpPanel
            onClose={() => setMcpOpen(false)}
            accounts={accounts}
            activeId={activeId}
            onSendToAccount={(id, text) => {
              setMcpOpen(false)
              sendSkillToAccount(id, text)
            }}
          />
        )}
        {appNote ? (
          <div className="vps-panel-note err app-note" role="status">
            <span>{appNote}</span>
            <button type="button" className="pool-json-note-close" aria-label={t.close} onClick={() => setAppNote(null)}>
              ✕
            </button>
          </div>
        ) : null}
        <FocusTopBar
          dockHidden={appSettings.sidebarHidden}
          onToggleDock={toggleDock}
          account={accounts.find((a) => a.id === activeId) ?? null}
          activePanel={slotOpen ? 'slot' : monitorOpen ? 'monitor' : skillOpen ? 'skill' : vpsOpen ? 'vps' : poolOpen ? 'pool' : mcpOpen ? 'mcp' : null}
          vpsOnline={Object.values(vpsStatuses).some((st) => st.state === 'online')}
          vpsRequired={vps.required}
          split={split}
          canSplit={tabs.length > 1}
          onToggleSplit={toggleSplit}
          onToggleSleep={(id) => void toggleSleep(id)}
          onOpenPanel={(panel) => {
            if (panel === 'slot') toggleSlot()
            else if (panel === 'monitor') toggleMonitor()
            else if (panel === 'skill') toggleSkill()
            else if (panel === 'vps') toggleVps()
            else if (panel === 'mcp') toggleMcp()
            else togglePool()
          }}
          onOpenSettings={() => setSettingsOpen(true)}
          onOpenBackup={() => setBackupOpen(true)}
          onOverlay={setFocusOverlay}
        />
        {split && panels.length > 0 ? (
          <PanelHeaders
            panels={panels}
            onClosePanel={closePanel}
            onChangeIp={openChangeIp}
            proxied={proxiedIds}
            vpsRouteFor={vpsRouteFor}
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
            vpsRouteFor={vpsRouteFor}
          />
        ) : null}

        {activeBlockedAccount && !poolOpen && !vpsOpen && !slotOpen && !monitorOpen && !skillOpen && !mcpOpen && (() => {
          const first = activeBlockedAccount
          const profile = vps.profiles.find((p) => p.id === first.vpsId) ?? null
          const st = first.vpsId ? vpsStatuses[first.vpsId] : undefined
          return (
            <VpsGateBanner
              profileName={profile?.name ?? ''}
              connecting={vpsBusy || st?.state === 'connecting'}
              error={vpsError ?? st?.error ?? null}
              noProfile={!profile}
              onConnect={() => void connectBlockedNow()}
            />
          )
        })()}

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

        {routeCheck && (() => {
          const acc = accounts.find((a) => a.id === routeCheck)
          if (!acc) return null
          return (
            <RouteCheckModal
              account={acc}
              countryName={(code) => {
                try {
                  const name = new Intl.DisplayNames([appSettings.language === 'id' ? 'id' : 'en'], { type: 'region' }).of(code)
                  return name && name !== code ? name : code
                } catch {
                  return code
                }
              }}
              onClose={() => {
                // Route check dibatalkan: batalkan juga skill "Kirim" yang menunggu.
                pendingSkillRef.current = null
                setRouteCheck(null)
              }}
              onOpen={() => confirmRoute(routeCheck)}
              onChangeRoute={() => changeRouteFromCheck(routeCheck)}
            />
          )
        })()}

        {proxy && (() => {
          const proxyAccount = accounts.find((a) => a.id === proxy.accountId) ?? null
          return (
            <ProxySetupModal
              accountId={proxy.accountId}
              accounts={accounts}
              onClose={() => void cancelConnect()}
              onDirect={() => void connectDirect()}
              onConfirm={(id, lock) => void connectProxy(id, lock)}
              vps={vps}
              statuses={vpsStatuses}
              onVps={setVps}
              onStatuses={refreshVpsStatuses}
              onAssigned={() => void refresh()}
              tzOptions={tzOptions}
              tzAuto={tzInfo.auto[proxy.accountId] ?? null}
              reconnect={!!proxy.reconnect}
              currentProxyId={proxyAccount?.proxyId ?? null}
              currentVpsId={proxyAccount?.vpsId ?? null}
              currentTimezone={proxyAccount?.timezone ?? ''}
              title={proxy.reconnect ? t.reconnectTitle : t.connection}
            />
          )
        })()}

        {changeAccount && (
          <ChangeProxyModal
            accountId={changeAccount.id}
            currentProxyId={changeAccount.proxyId ?? null}
            currentVpsId={changeAccount.vpsId ?? null}
            currentTimezone={changeAccount.timezone ?? ''}
            vps={vps}
            statuses={vpsStatuses}
            onVps={setVps}
            onStatuses={refreshVpsStatuses}
            onClose={() => setChangeIp(null)}
            onDone={(res) => void finishChangeIp(res)}
            onAssigned={() => void refresh()}
            tzOptions={tzOptions}
            tzAuto={tzInfo.auto[changeAccount.id] ?? null}
            onAccountUpdated={(acc) => setAccounts((prev) => prev.map((a) => (a.id === acc.id ? acc : a)))}
          />
        )}

        {settingsOpen && (
          <SettingsModal
            onClose={() => setSettingsOpen(false)}
            vps={vps}
            vpsStatuses={vpsStatuses}
            accounts={accounts}
            onVps={setVps}
            onStatuses={refreshVpsStatuses}
          />
        )}

        {backupOpen && (
          <BackupModal
            onClose={() => setBackupOpen(false)}
            onRestored={() => {
              window.muse.getSettings().then(setAppSettings).catch(() => undefined)
              window.muse.getVps().then(setVps).catch(() => undefined)
              refreshVpsStatuses()
              refreshTimezones()
            }}
          />
        )}

        {vpsHostkey && (
          <HostkeyModal prompt={vpsHostkey} onAnswer={(accept) => void answerHostkey(accept)} />
        )}
      </div>
    </I18nContext.Provider>
  )
}
