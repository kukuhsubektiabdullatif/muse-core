import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type {
  Account,
  AppSettings,
  ChangeProxyResult,
  MeterEntry,
  ProxyEntryView,
  TabsSnapshot,
  TimezoneOption,
  TimezonesResult,
  ViewVpsRoute,
  VpsState,
  VpsTunnelStatus
} from './types'
import {
  AboutDialog,
  AddAccountDialog,
  AddProxyDialog,
  AddVpnDialog,
  AvatarDialog,
  ChatHead,
  DetailDialog,
  HomeDashboard,
  ProxyDetailDialog,
  RenameDialog,
  SpeedDialog,
  TzDialog,
  vpnLabel,
  type AccountAction,
  type MenuItem,
  type RouteInfo
} from './components/GridDashboard'
import { PanelHeaders } from './components/PanelHeaders'
import { ConfirmModal } from './components/ConfirmModal'
import { ProxySetupModal } from './components/ProxySetupModal'
import { ChangeProxyModal } from './components/ChangeProxyModal'
import { SettingsModal } from './components/SettingsModal'
import { BackupModal } from './components/BackupModal'
import { GuideModal } from './components/GuideModal'
import { VpsGateBanner } from './components/VpsGateBanner'
import { RouteCheckModal } from './components/RouteCheckModal'
import { fileToJpegDataUrl } from './avatar'
import { setQuotaGroups, useQuotaGroups } from './quotaGroups'
import { watchTheme } from './theme'
import { I18nContext } from './I18nContext'
import { getDict } from './i18n'

type DeleteState = { id: string; label: string } | null
type DialogState =
  | { kind: 'addAccount' | 'addProxy' | 'addVpn' | 'proxyDetail' | 'guide' | 'settings' | 'backup' | 'about' }
  | { kind: 'rename' | 'tz' | 'avatar' | 'detail' | 'speed'; accountId: string }
  | null

const DEFAULT_SETTINGS: AppSettings = {
  notificationsEnabled: true,
  theme: 'dark',
  chromeHidden: true,
  language: 'id'
}

const EMPTY_SNAPSHOT: TabsSnapshot = { tabs: [], panels: [], split: false }

/**
 * MuseRoom konsep Grid kartu dashboard: beranda kartu akun tanpa panel
 * samping, chat berkepala sempit. View native diparkir (hideViews) setiap
 * beranda/dialog/menu chat terbuka, supaya tidak ada klik yang terasa diam.
 */
export function App(): JSX.Element {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [screen, setScreen] = useState<'home' | 'chat'>('home')
  const [dialog, setDialog] = useState<DialogState>(null)
  const [menuOpen, setMenuOpen] = useState(false)
  const [del, setDel] = useState<DeleteState>(null)
  /** Popup koneksi akun baru / sambung ulang akun logout. */
  const [proxy, setProxy] = useState<{ accountId: string; reconnect?: boolean } | null>(null)
  const [appNote, setAppNote] = useState<string | null>(null)
  const appNoteTimer = useRef<number | null>(null)
  const [blockedAttemptId, setBlockedAttemptId] = useState<string | null>(null)
  const [appSettings, setAppSettings] = useState<AppSettings>(DEFAULT_SETTINGS)
  const [snap, setSnap] = useState<TabsSnapshot>(EMPTY_SNAPSHOT)
  const [changeIp, setChangeIp] = useState<string | null>(null)
  const [routeCheck, setRouteCheck] = useState<string | null>(null)
  const [routeConfirmed, setRouteConfirmed] = useState<Set<string>>(() => new Set())
  const [activeId, setActiveId] = useState<string | null>(null)
  const [version, setVersion] = useState('')
  const [vps, setVps] = useState<VpsState>({ profiles: [], selected: null, required: false, autoConnect: false })
  const [vpsBusy, setVpsBusy] = useState(false)
  const [vpsError, setVpsError] = useState<string | null>(null)
  const [vpsStatuses, setVpsStatuses] = useState<Record<string, VpsTunnelStatus>>({})
  const [vpsExitIps, setVpsExitIps] = useState<Record<string, string>>({})
  const [tzOptions, setTzOptions] = useState<TimezoneOption[]>([])
  const [tzInfo, setTzInfo] = useState<TimezonesResult>({ options: [], effective: {}, explicit: {}, auto: {}, localeOptions: [], localeEffective: {}, localeAuto: {} })
  const [meter, setMeter] = useState<MeterEntry[]>([])
  const [proxies, setProxies] = useState<ProxyEntryView[]>([])
  const groups = useQuotaGroups()
  const t = getDict(appSettings.language)
  const appSettingsRef = useRef(appSettings)
  appSettingsRef.current = appSettings
  const { tabs, panels, split } = snap

  useEffect(() => {
    window.muse
      .getVersion()
      .then((v) => {
        if (v) {
          setVersion(v)
          document.title = `MuseRoom ${v}`
        }
      })
      .catch(() => undefined)
  }, [])

  const refresh = useCallback(async () => {
    setAccounts(await window.muse.listAccounts())
    setActiveId(await window.muse.getActive())
  }, [])

  /** Monitoring beranda: kelompok kuota Webshare + meter + daftar proxy. */
  const loadMonitoring = useCallback(() => {
    window.muse.quotaGroups().then(setQuotaGroups).catch(() => undefined)
    window.muse.quotaMeter().then(setMeter).catch(() => undefined)
    window.muse.listProxies().then(setProxies).catch(() => undefined)
  }, [])

  useEffect(() => {
    void refresh()
    loadMonitoring()
    // Kelompok basi disegarkan sekali di awal (tanpa memaksa), seperti panel lama.
    window.muse
      .quotaGroups()
      .then(async (list) => {
        for (const g of list.filter((x) => x.stale)) {
          setQuotaGroups(await window.muse.quotaGroupRefresh(g.id, false))
        }
      })
      .catch(() => undefined)
    const timer = window.setInterval(loadMonitoring, 15000)
    window.muse.listTabs().then(setSnap).catch(() => undefined)
    const offActive = window.muse.onActiveChanged((id) => setActiveId(id))
    const offChanged = window.muse.onAccountChanged((account) => {
      setAccounts((prev) => prev.map((a) => (a.id === account.id ? account : a)))
    })
    const offList = window.muse.onListChanged((list) => {
      setAccounts(list)
      window.muse.getActive().then(setActiveId).catch(() => undefined)
    })
    const offTabs = window.muse.onTabsChanged((s) => setSnap(s))
    const offPool = window.muse.onPoolReplaced((entries) => setProxies(entries))
    return () => {
      window.clearInterval(timer)
      offActive()
      offChanged()
      offList()
      offTabs()
      offPool()
    }
  }, [refresh, loadMonitoring])

  const refreshTimezones = useCallback(() => {
    window.muse
      .getTimezones()
      .then((res) => {
        setTzInfo(res)
        if (res.options.length) setTzOptions(res.options)
      })
      .catch(() => undefined)
  }, [])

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

  useEffect(() => {
    const syncVps = (): void => {
      window.muse.getVps().then(setVps).catch(() => undefined)
      refreshVpsStatuses()
    }
    syncVps()
    const offStatus = window.muse.onVpsStatus((status) => {
      const id = status.profileId
      if (!id) return
      setVpsStatuses((prev) => ({ ...prev, [id]: status }))
      if (status.state === 'online') setVpsError(null)
      if (status.state !== 'online') {
        setVpsExitIps((prev) => {
          if (!(id in prev)) return prev
          const next = { ...prev }
          delete next[id]
          return next
        })
      }
      refreshTimezones()
    })
    const offState = window.muse.onVpsState((state) => {
      setVps(state)
      refreshTimezones()
    })
    return () => {
      offStatus()
      offState()
    }
  }, [refreshVpsStatuses, refreshTimezones])

  // IP keluar profil VPN yang sedang online, untuk kartu/chathead.
  useEffect(() => {
    for (const profile of vps.profiles) {
      if (vpsStatuses[profile.id]?.state !== 'online') continue
      if (vpsExitIps[profile.id]) continue
      window.muse
        .testVpsExitIp(profile.id)
        .then((res) => {
          if (res.ok && res.ip) {
            setVpsExitIps((prev) => ({ ...prev, [profile.id]: res.ip as string }))
          }
        })
        .catch(() => undefined)
    }
  }, [vps.profiles, vpsStatuses, vpsExitIps])

  useEffect(() => {
    refreshTimezones()
  }, [refreshTimezones, accounts, vps])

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

  useEffect(() => {
    const off = window.muse.onViewsHidden((hidden) => {
      document.documentElement.classList.toggle('views-hidden', hidden)
    })
    return off
  }, [])

  const blockedAccounts = useMemo(() => {
    if (!vps.required) return []
    return accounts.filter(
      (a) =>
        a.vpsId &&
        a.siap &&
        vps.profiles.some((p) => p.id === a.vpsId) &&
        vpsStatuses[a.vpsId]?.state !== 'online'
    )
  }, [vps.required, vps.profiles, accounts, vpsStatuses])

  const activeBlockedAccount = useMemo(() => {
    if (!blockedAttemptId) return null
    return blockedAccounts.find((a) => a.id === blockedAttemptId) ?? null
  }, [blockedAccounts, blockedAttemptId])

  // Parkir view native: beranda, dialog apa pun, menu chat, banner gate.
  // Tanpa ini child webview native menutupi HTML dan klik terasa diam.
  useEffect(() => {
    const modalOpen =
      !!dialog || !!proxy || !!changeIp || !!del || !!routeCheck || !!activeBlockedAccount
    window.muse.hideViews(screen === 'home' || modalOpen || menuOpen).catch(() => undefined)
  }, [screen, dialog, proxy, changeIp, del, routeCheck, activeBlockedAccount, menuOpen])

  const flashAppNote = useCallback((text: string) => {
    setAppNote(text)
    if (appNoteTimer.current) window.clearTimeout(appNoteTimer.current)
    appNoteTimer.current = window.setTimeout(() => setAppNote(null), 4200)
  }, [])

  useEffect(() => {
    const offOk = window.muse.onLinkOpenedExternal((host) =>
      flashAppNote(getDict(appSettingsRef.current.language).linkOpenedExternal(host))
    )
    const offErr = window.muse.onLinkOpenFailed((host) =>
      flashAppNote(getDict(appSettingsRef.current.language).linkOpenFailed(host))
    )
    return () => {
      offOk()
      offErr()
    }
  }, [flashAppNote])

  const openAccountNow = useCallback(async (id: string) => {
    try {
      await window.muse.showAccount(id)
    } catch (err) {
      console.warn('accounts_show refused:', err)
      if (String(err).includes('Mode wajib VPS')) setBlockedAttemptId(id)
      return
    }
    setActiveId(id)
    setBlockedAttemptId(null)
    setScreen('chat')
  }, [])

  const handleShow = useCallback(
    async (id: string) => {
      let account = accounts.find((a) => a.id === id)
      if (account?.asleep) {
        await window.muse.wakeAccount(id)
        account = { ...account, asleep: false }
        void refresh()
      }
      if (account && account.siap && !account.loggedIn) {
        setProxy({ accountId: id, reconnect: true })
        return
      }
      if (account && vps.required && account.vpsId && vpsStatuses[account.vpsId]?.state !== 'online') {
        await openAccountNow(id)
        return
      }
      if (tabs.some((tab) => tab.accountId === id)) {
        await openAccountNow(id)
        return
      }
      const autoVps = vps.autoConnect && !!account?.vpsId
      if (account && !routeConfirmed.has(id) && !autoVps) {
        setRouteCheck(id)
        return
      }
      if (autoVps) {
        setRouteConfirmed((prev) => new Set(prev).add(id))
      }
      await openAccountNow(id)
    },
    [accounts, tabs, vps.required, vpsStatuses, vps.autoConnect, routeConfirmed, openAccountNow, refresh]
  )

  // Angka 1-9 pindah akun (tanpa modifier, tanpa dialog terbuka).
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      const el = e.target as HTMLElement | null
      const typing =
        !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable)
      if (typing || e.ctrlKey || e.altKey || e.metaKey || dialog || proxy || changeIp || del || routeCheck) return
      const n = Number(e.key)
      if (!Number.isInteger(n) || n < 1 || n > 9) return
      const target = accounts.filter((a) => a.siap)[n - 1]
      if (target) void handleShow(target.id)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [accounts, handleShow, dialog, proxy, changeIp, del, routeCheck])

  const confirmRoute = useCallback(
    (id: string) => {
      setRouteConfirmed((prev) => new Set(prev).add(id))
      setRouteCheck(null)
      void openAccountNow(id)
    },
    [openAccountNow]
  )

  /** +Akun: nama dari dialog mockup, lalu popup jalur yang sudah ada. */
  const submitAddAccount = useCallback(
    async (name: string) => {
      setDialog(null)
      try {
        const account = await window.muse.addAccount(name ? { label: name } : undefined)
        if (account) setProxy({ accountId: account.id })
      } catch (err) {
        flashAppNote(String(err))
      }
    },
    [flashAppNote]
  )

  /** +Proxy: langsung dialog API key Webshare -> quota_group_add. */
  const submitAddProxy = useCallback(
    async (name: string, apiKey: string) => {
      const next = await window.muse.quotaGroupAdd(name, apiKey)
      setQuotaGroups(next)
      loadMonitoring()
      setDialog(null)
      flashAppNote(getDict(appSettingsRef.current.language).gridProxyAdded(name))
    },
    [loadMonitoring, flashAppNote]
  )

  const connectDirect = useCallback(async () => {
    const current = proxy
    if (!current) return
    setProxy(null)
    const res = current.reconnect
      ? await window.muse.changeAccountProxy(current.accountId, null, false)
      : await window.muse.connectAccount(current.accountId, null, false)
    if (!res.ok) return
    await refresh()
    loadMonitoring()
    setRouteConfirmed((prev) => new Set(prev).add(current.accountId))
    await openAccountNow(current.accountId)
  }, [proxy, refresh, loadMonitoring, openAccountNow])

  const connectProxy = useCallback(
    async (proxyId: string, lock: boolean) => {
      const current = proxy
      if (!current) return
      setProxy(null)
      const res = current.reconnect
        ? await window.muse.changeAccountProxy(current.accountId, proxyId, lock)
        : await window.muse.connectAccount(current.accountId, proxyId, lock)
      if (!res.ok) {
        if (current.reconnect) {
          const tt = getDict(appSettingsRef.current.language)
          const reason = 'reason' in res ? res.reason : ''
          flashAppNote(
            reason === 'held' ? tt.popupHeld : reason === 'unreachable' ? tt.changeIpFailed : tt.changeIpMissing
          )
        }
        return
      }
      await refresh()
      loadMonitoring()
      setRouteConfirmed((prev) => new Set(prev).add(current.accountId))
      await openAccountNow(current.accountId)
    },
    [proxy, refresh, loadMonitoring, openAccountNow, flashAppNote]
  )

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
    setDel(null)
    setAccounts((prev) => prev.filter((a) => a.id !== id))
    setActiveId((prev) => (prev === id ? null : prev))
    if (activeId === id) setScreen('home')
    setRouteConfirmed((prev) => {
      if (!prev.has(id)) return prev
      const next = new Set(prev)
      next.delete(id)
      return next
    })
    try {
      await window.muse.removeAccount(id)
    } catch (err) {
      console.warn('removeAccount failed:', err)
      flashAppNote(getDict(appSettingsRef.current.language).removeFailed)
    } finally {
      await refresh()
      loadMonitoring()
    }
  }, [del, activeId, refresh, loadMonitoring, flashAppNote])

  const toggleSleep = useCallback(
    async (id: string) => {
      const account = accounts.find((a) => a.id === id)
      if (!account) return
      if (account.asleep) {
        await window.muse.wakeAccount(id)
      } else {
        await window.muse.sleepAccount(id)
        if (screen === 'chat' && activeId === id) setScreen('home')
      }
      await refresh()
    },
    [accounts, refresh, screen, activeId]
  )

  const updateAccountField = useCallback(
    async (id: string, patch: Partial<Account>) => {
      const updated = await window.muse.updateAccount(id, patch)
      if (updated) {
        setAccounts((prev) => prev.map((a) => (a.id === id ? updated : a)))
      } else {
        await refresh()
      }
    },
    [refresh]
  )

  const handleAccountAction = useCallback(
    (action: AccountAction, account: Account) => {
      if (action === 'route') setChangeIp(account.id)
      else if (action === 'sleep') void toggleSleep(account.id)
      else if (action === 'delete') requestDelete(account.id)
      else setDialog({ kind: action, accountId: account.id })
    },
    [toggleSleep, requestDelete]
  )

  /** Tes kecepatan nyata: latensi probe proxy, atau cek jalur untuk VPN/lansung. */
  const runSpeedTest = useCallback(
    async (account: Account): Promise<string> => {
      const tt = getDict(appSettingsRef.current.language)
      if (account.proxyId && !(account.vpsId && vpsStatuses[account.vpsId]?.state === 'online')) {
        const entryId = account.proxyId
        const startedAt = Date.now()
        const result = await new Promise<string>((resolve) => {
          let done = false
          const finish = (text: string): void => {
            if (done) return
            done = true
            off()
            window.clearTimeout(timer)
            resolve(text)
          }
          const off = window.muse.onProxyChanged((entry) => {
            if (entry.id !== entryId) return
            const probe = entry.probeTerakhir
            if (!probe || new Date(probe.waktu).getTime() < startedAt - 1000) return
            if (probe.latencyMs !== null && probe.ipKeluar) {
              finish(
                `${tt.gridSpeedLatency(Math.round(probe.latencyMs))} · IP ${probe.ipKeluar}` +
                  (probe.negaraKeluar ? ` · ${probe.negaraKeluar}` : '')
              )
            } else if (probe.ipKeluar) {
              finish(`${tt.gridSpeedNoLatency} IP ${probe.ipKeluar}`)
            } else {
              finish(tt.gridSpeedFailed)
            }
          })
          const timer = window.setTimeout(() => finish(tt.gridSpeedFailed), 25000)
          window.muse.probeProxy(entryId).catch((err) => finish(String(err)))
        })
        loadMonitoring()
        return result
      }
      const res = await window.muse.checkRoute(account.id)
      if (!res.ok) return `${tt.gridSpeedFailed}${res.error ? ` ${res.error}` : ''}`
      return `${tt.gridSpeedNoLatency}${res.ip ? ` IP ${res.ip}` : ''}${res.country ? ` · ${res.country}` : ''}`
    },
    [vpsStatuses, loadMonitoring]
  )

  const changeAccount = changeIp ? (accounts.find((a) => a.id === changeIp) ?? null) : null

  const finishChangeIp = useCallback(
    async (res: ChangeProxyResult) => {
      const id = changeIp
      if (id) {
        setRouteConfirmed((prev) => {
          const next = new Set(prev)
          next.delete(id)
          return next
        })
      }
      setChangeIp(null)
      void res
      await refresh()
      loadMonitoring()
      if (id) setRouteCheck(id)
    },
    [refresh, loadMonitoring, changeIp]
  )

  const proxiedIds = useMemo(
    () => new Set(accounts.filter((a) => !!a.proxyId).map((a) => a.id)),
    [accounts]
  )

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

  /** Jalur nyata akun sekarang: VPN online menang, lalu proxy, lalu langsung. */
  const routeOf = useCallback(
    (account: Account): RouteInfo => {
      const accountMeter = meter.find((e) => e.label === account.id)
      const accountToday = accountMeter ? accountMeter.todayUp + accountMeter.todayDown : null
      const profile = account.vpsId ? vps.profiles.find((p) => p.id === account.vpsId) : null
      if (profile && vpsStatuses[profile.id]?.state === 'online') {
        const vpsMeter = meter.find((e) => e.label === `vps:${profile.name}`)
        return {
          kind: 'vpn',
          label: vpnLabel(profile.name),
          ip: vpsExitIps[profile.id] ?? null,
          todayBytes: accountToday ?? (vpsMeter ? vpsMeter.todayUp + vpsMeter.todayDown : 0)
        }
      }
      const entry = account.proxyId ? proxies.find((e) => e.id === account.proxyId) : null
      if (entry) {
        return {
          kind: 'proxy',
          label: entry.groupId ? t.gridProxyWebshare : t.gridRouteProxy,
          ip: entry.probeTerakhir?.ipKeluar ?? null,
          todayBytes: accountToday ?? 0
        }
      }
      return {
        kind: 'direct',
        label: t.gridRouteDirect,
        ip: null,
        todayBytes: accountToday
      }
    },
    [meter, vps.profiles, vpsStatuses, vpsExitIps, proxies, t]
  )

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
      setBlockedAttemptId(null)
    } catch (err) {
      setVpsError(String(err))
      refreshVpsStatuses()
    } finally {
      setVpsBusy(false)
    }
  }, [vpsBusy, activeBlockedAccount, refreshVpsStatuses])

  const infoItems: MenuItem[] = [
    { kind: 'header', label: 'MuseRoom' },
    { kind: 'item', label: t.guideTitle, onClick: () => setDialog({ kind: 'guide' }) },
    { kind: 'item', label: t.settingsTitle, onClick: () => setDialog({ kind: 'settings' }) },
    { kind: 'item', label: t.backupTitle, onClick: () => setDialog({ kind: 'backup' }) },
    { kind: 'item', label: t.about, onClick: () => setDialog({ kind: 'about' }) }
  ]

  const activeAccount =
    accounts.find((a) => a.id === activeId) ??
    accounts.find((a) => a.id === tabs.find((tab) => tab.active)?.accountId) ??
    null

  const chatMenuItems: MenuItem[] = activeAccount
    ? [
        { kind: 'header', label: activeAccount.label },
        { kind: 'item', label: t.gridSpeedTest, onClick: () => handleAccountAction('speed', activeAccount) },
        { kind: 'item', label: t.gridChangeRoute, onClick: () => handleAccountAction('route', activeAccount) },
        { kind: 'item', label: t.gridTzLanguage, onClick: () => handleAccountAction('tz', activeAccount) },
        { kind: 'item', label: t.gridChangeAvatar, onClick: () => handleAccountAction('avatar', activeAccount) },
        { kind: 'item', label: t.gridRename, onClick: () => handleAccountAction('rename', activeAccount) },
        { kind: 'item', label: t.gridTechDetail, onClick: () => handleAccountAction('detail', activeAccount) },
        {
          kind: 'item',
          label: activeAccount.asleep ? t.gridWake : t.gridSleep,
          onClick: () => handleAccountAction('sleep', activeAccount)
        },
        { kind: 'sep' },
        { kind: 'item', label: t.gridNavBack, onClick: () => void window.muse.goBack() },
        { kind: 'item', label: t.gridNavForward, onClick: () => void window.muse.goForward() },
        { kind: 'item', label: t.gridNavReload, onClick: () => void window.muse.reload() },
        {
          kind: 'item',
          label: t.gridNavHome,
          onClick: () => void window.muse.loadUrl('https://muse.ai')
        },
        { kind: 'item', label: t.gridNavSite, onClick: () => void window.muse.toggleSite() },
        {
          kind: 'item',
          label: split ? t.gridSplitOff : t.gridSplitOn,
          disabled: !split && tabs.length < 2,
          onClick: () => void window.muse.toggleSplit()
        },
        {
          kind: 'item',
          label: t.gridNewTab,
          onClick: () => void window.muse.newTabFor(activeAccount.id)
        },
        {
          kind: 'item',
          label: t.gridCloseTab,
          onClick: () => {
            const tab = tabs.find((x) => x.accountId === activeAccount.id)
            if (tab) void window.muse.closeTab(tab.id)
            setScreen('home')
          }
        },
        {
          kind: 'item',
          label: t.gridOpenWindow,
          onClick: () => void window.muse.openInWindow(activeAccount.id)
        },
        { kind: 'sep' },
        { kind: 'item', label: t.gridAddAccount, onClick: () => setDialog({ kind: 'addAccount' }) },
        { kind: 'item', label: t.gridAddProxy, onClick: () => setDialog({ kind: 'addProxy' }) },
        { kind: 'item', label: t.gridAddVpn, onClick: () => setDialog({ kind: 'addVpn' }) },
        { kind: 'sep' },
        ...infoItems.slice(1),
        { kind: 'sep' },
        {
          kind: 'item',
          label: t.gridDeleteAccount,
          danger: true,
          onClick: () => handleAccountAction('delete', activeAccount)
        }
      ]
    : infoItems

  const dialogAccount =
    dialog && 'accountId' in dialog ? (accounts.find((a) => a.id === dialog.accountId) ?? null) : null

  return (
    <I18nContext.Provider value={{ lang: appSettings.language, t }}>
      <div className="app grid-app">
        {screen === 'home' ? (
          <HomeDashboard
            accounts={accounts}
            groups={groups}
            vps={vps}
            vpsStatuses={vpsStatuses}
            routeOf={routeOf}
            infoItems={infoItems}
            onOpen={(id) => void handleShow(id)}
            onAddAccount={() => setDialog({ kind: 'addAccount' })}
            onAddProxy={() => setDialog({ kind: 'addProxy' })}
            onAddVpn={() => setDialog({ kind: 'addVpn' })}
            onProxyDetail={() => setDialog({ kind: 'proxyDetail' })}
            onVpnDetail={() => setDialog({ kind: 'addVpn' })}
            onAccountAction={handleAccountAction}
          />
        ) : (
          <>
            <ChatHead
              accounts={accounts}
              active={activeAccount}
              route={activeAccount ? routeOf(activeAccount) : null}
              menuItems={chatMenuItems}
              note={appNote}
              onMenuOpen={setMenuOpen}
              onBack={() => setScreen('home')}
              onSwitch={(id) => void handleShow(id)}
            />
            {split && panels.length > 0 ? (
              <PanelHeaders
                panels={panels}
                onClosePanel={(tabId) => void window.muse.closePanel(tabId)}
                onChangeIp={(accountId) => setChangeIp(accountId)}
                proxied={proxiedIds}
                vpsRouteFor={vpsRouteFor}
              />
            ) : null}
          </>
        )}

        {appNote && screen === 'home' ? (
          <div className="grid-toast" role="status">
            {appNote}
          </div>
        ) : null}

        {activeBlockedAccount
          ? (() => {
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
                  onClose={() => setBlockedAttemptId(null)}
                />
              )
            })()
          : null}

        {dialog?.kind === 'addAccount' ? (
          <AddAccountDialog onClose={() => setDialog(null)} onSubmit={(name) => void submitAddAccount(name)} />
        ) : null}
        {dialog?.kind === 'addProxy' ? (
          <AddProxyDialog
            existingNames={groups.map((g) => g.name)}
            onClose={() => setDialog(null)}
            onSubmit={submitAddProxy}
          />
        ) : null}
        {dialog?.kind === 'proxyDetail' ? (
          <ProxyDetailDialog
            groups={groups}
            onClose={() => setDialog(null)}
            onAdd={() => setDialog({ kind: 'addProxy' })}
            onRefresh={async (id) => { setQuotaGroups(await window.muse.quotaGroupRefresh(id, true)); loadMonitoring() }}
            onRename={async (id, name) => { setQuotaGroups(await window.muse.quotaGroupRename(id, name)) }}
            onRemove={async (id) => { setQuotaGroups(await window.muse.quotaGroupRemove(id)); loadMonitoring() }}
            onRekey={async (id, apiKey) => { setQuotaGroups(await window.muse.quotaGroupRekey(id, apiKey)); loadMonitoring() }}
          />
        ) : null}
        {dialog?.kind === 'addVpn' ? (
          <AddVpnDialog
            vps={vps}
            statuses={vpsStatuses}
            onClose={() => setDialog(null)}
            onSave={async (input, secret) => {
              setVps(await window.muse.saveVps(input, secret))
              refreshVpsStatuses()
            }}
            onConnect={async (id) => {
              await window.muse.connectVps(id)
              setVps(await window.muse.getVps())
              refreshVpsStatuses()
            }}
            onDisconnect={async (id) => {
              await window.muse.disconnectVpsProfile(id)
              refreshVpsStatuses()
            }}
            onDelete={async (id) => {
              setVps(await window.muse.deleteVps(id))
              refreshVpsStatuses()
              void refresh()
            }}
          />
        ) : null}
        {dialog?.kind === 'guide' ? <GuideModal onClose={() => setDialog(null)} /> : null}
        {dialog?.kind === 'settings' ? (
          <SettingsModal
            onClose={() => setDialog(null)}
            vps={vps}
            onVps={setVps}
          />
        ) : null}
        {dialog?.kind === 'backup' ? (
          <BackupModal
            onClose={() => setDialog(null)}
            onRestored={() => {
              window.muse.getSettings().then(setAppSettings).catch(() => undefined)
              window.muse.getVps().then(setVps).catch(() => undefined)
              refreshVpsStatuses()
              refreshTimezones()
              void refresh()
              loadMonitoring()
            }}
          />
        ) : null}
        {dialog?.kind === 'about' ? (
          <AboutDialog version={version} onClose={() => setDialog(null)} />
        ) : null}
        {dialog?.kind === 'rename' && dialogAccount ? (
          <RenameDialog
            account={dialogAccount}
            onClose={() => setDialog(null)}
            onSave={(label) => updateAccountField(dialogAccount.id, { label })}
          />
        ) : null}
        {dialog?.kind === 'tz' && dialogAccount ? (
          <TzDialog
            account={dialogAccount}
            tzOptions={tzOptions}
            tzAuto={tzInfo.auto[dialogAccount.id] ?? null}
            localeOptions={tzInfo.localeOptions}
            localeAuto={tzInfo.localeAuto[dialogAccount.id] ?? null}
            onClose={() => setDialog(null)}
            onSave={(timezone, locale) => updateAccountField(dialogAccount.id, { timezone, locale })}
          />
        ) : null}
        {dialog?.kind === 'avatar' && dialogAccount ? (
          <AvatarDialog
            account={dialogAccount}
            onClose={() => setDialog(null)}
            onColor={(color) => updateAccountField(dialogAccount.id, { avatarColor: color })}
            onPhoto={async (file) => {
              const dataUrl = await fileToJpegDataUrl(file, 256 * 1024)
              await updateAccountField(dialogAccount.id, { avatarPhoto: dataUrl })
            }}
            onRemovePhoto={() => updateAccountField(dialogAccount.id, { avatarPhoto: '' })}
          />
        ) : null}
        {dialog?.kind === 'detail' && dialogAccount ? (
          <DetailDialog
            account={dialogAccount}
            route={routeOf(dialogAccount)}
            proxyEntry={
              dialogAccount.proxyId
                ? (proxies.find((e) => e.id === dialogAccount.proxyId) ?? null)
                : null
            }
            tzEffective={tzInfo.effective[dialogAccount.id] ?? null}
            localeEffective={tzInfo.localeEffective[dialogAccount.id] ?? null}
            onClose={() => setDialog(null)}
          />
        ) : null}
        {dialog?.kind === 'speed' && dialogAccount ? (
          <SpeedDialog
            account={dialogAccount}
            onClose={() => setDialog(null)}
            run={() => runSpeedTest(dialogAccount)}
          />
        ) : null}

        {del ? (
          <ConfirmModal
            title={t.removeTitle(del.label)}
            message={t.removeMessage}
            confirmLabel={t.removeConfirm}
            cancelLabel={t.cancel}
            onConfirm={() => void commitDelete()}
            onCancel={() => setDel(null)}
          />
        ) : null}

        {routeCheck
          ? (() => {
              const acc = accounts.find((a) => a.id === routeCheck)
              if (!acc) return null
              return (
                <RouteCheckModal
                  account={acc}
                  countryName={(code) => {
                    try {
                      const name = new Intl.DisplayNames(
                        [appSettings.language === 'id' ? 'id' : 'en'],
                        { type: 'region' }
                      ).of(code)
                      return name && name !== code ? name : code
                    } catch {
                      return code
                    }
                  }}
                  onClose={() => setRouteCheck(null)}
                  onOpen={() => confirmRoute(routeCheck)}
                  onChangeRoute={() => {
                    setRouteCheck(null)
                    setChangeIp(routeCheck)
                  }}
                />
              )
            })()
          : null}

        {proxy
          ? (() => {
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
            })()
          : null}

        {changeAccount ? (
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
            onAccountUpdated={(acc) =>
              setAccounts((prev) => prev.map((a) => (a.id === acc.id ? acc : a)))
            }
          />
        ) : null}
      </div>
    </I18nContext.Provider>
  )
}
