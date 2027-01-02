import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import type { Account, ProxyEntryView, TimezoneOption, VpsInput, VpsState, VpsTunnelStatus } from '../types'
import { AVATAR_COLOR_IDS, AVATAR_COLOR_HEX, avatarColorHex, avatarImage, initialOf } from '../avatar'
import { useI18n } from '../I18nContext'
import { LOGO_LOCKUP } from '../logo'
import type { QuotaGroup } from '../quotaGroups'
import { TimezoneSelect } from './TimezoneSelect'

// MuseRoom konsep Grid kartu dashboard (mockup konsep 3): beranda tanpa
// panel samping, kepala chat sempit, dialog +Akun/+Proxy/+VPN, menu ⋮
// akun, dan ⓘ. Ukuran/warna/radius mengikuti mockup persis (styles.css
// bagian "Grid kartu dashboard") — jangan diubah beda dari mockup.

export type RouteKind = 'vpn' | 'proxy' | 'direct'

export interface RouteInfo {
  kind: RouteKind
  label: string
  ip: string | null
  /** Data hari ini dari quota_meter; null = tidak terukur untuk jalur ini. */
  todayBytes: number | null
}

export type AccountAction =
  | 'speed'
  | 'route'
  | 'tz'
  | 'avatar'
  | 'rename'
  | 'detail'
  | 'sleep'
  | 'delete'

export type MenuItem =
  | { kind: 'header'; label: string }
  | { kind: 'sep' }
  | { kind: 'item'; label: string; danger?: boolean; disabled?: boolean; onClick: () => void }

export function vpnLabel(name: string): string {
  const rest = name.replace(/^(vpn|vps)\s+/i, '').trim()
  return rest ? `VPN ${rest}` : 'VPN'
}

export function fmtBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

function Avatar({ account, size }: { account: Account; size: 'card' | 'strip' }): JSX.Element {
  const img = avatarImage(account)
  return (
    <span
      className={`grid-avatar grid-avatar-${size}`}
      style={img ? undefined : { background: avatarColorHex(account.avatarColor) }}
    >
      {img ? <img src={img} alt="" /> : initialOf(account.label)}
      {size === 'strip' && account.unread > 0 ? (
        <span className="grid-unread">{account.unread > 99 ? '99+' : account.unread}</span>
      ) : null}
    </span>
  )
}

/** Tombol + popover menu mockup (.pop): posisi fixed dari tombol pemicu. */
export function MenuButton({
  className,
  label,
  ariaLabel,
  items,
  onOpenChange
}: {
  className: string
  label: ReactNode
  ariaLabel: string
  items: MenuItem[]
  /** Menu terbuka di atas chat: view native harus diparkir dulu (tidak klik diam). */
  onOpenChange?: (open: boolean) => void
}): JSX.Element {
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null)
  useEffect(() => {
    onOpenChange?.(!!pos)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pos])
  const wrapRef = useRef<HTMLSpanElement>(null)
  const popRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!pos) return
    const onDown = (e: MouseEvent): void => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setPos(null)
    }
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') setPos(null)
    }
    window.addEventListener('mousedown', onDown)
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('mousedown', onDown)
      window.removeEventListener('keydown', onKey)
    }
  }, [pos])

  const toggle = (e: React.MouseEvent<HTMLButtonElement>): void => {
    e.stopPropagation()
    if (pos) {
      setPos(null)
      return
    }
    const r = e.currentTarget.getBoundingClientRect()
    const width = 254
    const left = Math.max(8, Math.min(r.left, window.innerWidth - width))
    // Menu panjang (kepala chat) dibuka ke atas bila ruang bawah tidak cukup.
    const estHeight = items.length * 38 + 16
    const top =
      r.bottom + 6 + estHeight > window.innerHeight - 8
        ? Math.max(8, r.top - estHeight - 6)
        : r.bottom + 6
    setPos({ left, top })
  }

  return (
    <span className="grid-menu-wrap" ref={wrapRef}>
      <button
        type="button"
        className={className}
        aria-label={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={!!pos}
        onClick={toggle}
      >
        {label}
      </button>
      {pos ? (
        <div
          className="grid-pop"
          role="menu"
          ref={popRef}
          style={{ left: pos.left, top: pos.top }}
          onMouseDown={(e) => e.stopPropagation()}
        >
          {items.map((item, i) => {
            if (item.kind === 'header') return <div key={i} className="grid-pop-head">{item.label}</div>
            if (item.kind === 'sep') return <div key={i} className="grid-pop-sep" />
            return (
              <button
                key={i}
                type="button"
                role="menuitem"
                className={item.danger ? 'danger' : ''}
                disabled={item.disabled}
                onClick={() => {
                  setPos(null)
                  item.onClick()
                }}
              >
                {item.label}
              </button>
            )
          })}
        </div>
      ) : null}
    </span>
  )
}

/** Dialog mockup (.overlay/.dialog). Klik luar / Escape menutup. */
export function GridDialog({
  title,
  onClose,
  children
}: {
  title: string
  onClose: () => void
  children: ReactNode
}): JSX.Element {
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])
  return (
    <div
      className="grid-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div className="grid-dialog" role="dialog" aria-modal="true" aria-label={title}>
        <h3>{title}</h3>
        {children}
      </div>
    </div>
  )
}

function accountMenuItems(
  account: Account,
  t: ReturnType<typeof useI18n>['t'],
  onAction: (action: AccountAction, account: Account) => void
): MenuItem[] {
  const item = (action: AccountAction, label: string, danger?: boolean): MenuItem => ({
    kind: 'item',
    label,
    danger,
    onClick: () => onAction(action, account)
  })
  return [
    { kind: 'header', label: account.label },
    item('speed', t.gridSpeedTest),
    item('route', t.gridChangeRoute),
    item('tz', t.gridTzLanguage),
    item('avatar', t.gridChangeAvatar),
    item('rename', t.gridRename),
    item('detail', t.gridTechDetail),
    item('sleep', account.asleep ? t.gridWake : t.gridSleep),
    item('delete', t.gridDeleteAccount, true)
  ]
}

type HomeProps = {
  accounts: Account[]
  groups: QuotaGroup[]
  vps: VpsState
  vpsStatuses: Record<string, VpsTunnelStatus>
  routeOf: (account: Account) => RouteInfo
  infoItems: MenuItem[]
  onOpen: (id: string) => void
  onAddAccount: () => void
  onAddProxy: () => void
  onAddVpn: () => void
  onProxyDetail: () => void
  onVpnDetail: () => void
  onAccountAction: (action: AccountAction, account: Account) => void
}

export function HomeDashboard(p: HomeProps): JSX.Element {
  const { t } = useI18n()
  const ready = p.accounts.filter((a) => a.siap)
  const awake = ready.filter((a) => !a.asleep)
  const sleeping = ready.filter((a) => a.asleep)

  const readable = p.groups.filter((g) => g.officialOk && g.quotaBytes > 0)
  const quotaTotal = readable.reduce((s, g) => s + g.quotaBytes, 0)
  const usedTotal = readable.reduce((s, g) => s + g.usedBytes, 0)
  const leftTotal = Math.max(0, quotaTotal - usedTotal)
  const leftPct = quotaTotal > 0 ? Math.min(100, (leftTotal / quotaTotal) * 100) : 0

  const onlineProfile = p.vps.profiles.find((pr) => p.vpsStatuses[pr.id]?.state === 'online') ?? null
  const connectingProfile =
    p.vps.profiles.find((pr) => p.vpsStatuses[pr.id]?.state === 'connecting') ?? null
  const vpnProfile = onlineProfile ?? connectingProfile ?? p.vps.profiles[0] ?? null
  const vpnUsers = vpnProfile ? ready.filter((a) => a.vpsId === vpnProfile.id) : []

  return (
    <main className="dash">
      <div className="dashhead">
        <div className="logo-plaque">
          <img src={LOGO_LOCKUP} alt="MuseRoom" />
        </div>
        <span className="sp" />
        <div className="acts">
          <button type="button" className="grid-btn primary" onClick={p.onAddAccount}>
            {t.gridAddAccount}
          </button>
          <button type="button" className="grid-btn" onClick={p.onAddProxy}>
            {t.gridAddProxy}
          </button>
          <button type="button" className="grid-btn" onClick={p.onAddVpn}>
            {t.gridAddVpn}
          </button>
          <MenuButton className="grid-iconbtn" label="ⓘ" ariaLabel={t.gridInfoLabel} items={p.infoItems} />
        </div>
      </div>

      <div className="kpis">
        <div className="kpi">
          <div className="k">{t.gridAccountsAwake}</div>
          <div className="v">{t.gridOf(awake.length, ready.length)}</div>
          <p>
            {ready.length === 0
              ? t.gridNoAccountsYet
              : sleeping.length
                ? t.gridSleepingNames(sleeping.map((a) => a.label).join(', '))
                : t.gridAllAwake}
          </p>
        </div>
        <button type="button" className="kpi kpi-click" onClick={p.onProxyDetail}>
          <div className="k">{t.gridProxyWebshare}</div>
          <div className="v">{readable.length ? t.gridProxyLeft(fmtBytes(leftTotal)) : '—'}</div>
          {readable.length ? (
            <div className="grid-bar">
              <i style={{ width: `${leftPct}%` }} />
            </div>
          ) : null}
          <p>
            {readable.length
              ? t.gridProxyQuotaOf(fmtBytes(quotaTotal))
              : p.groups.length
                ? t.gridProxyUnread
                : t.gridProxyNone}
          </p>
          <p className="kpi-hint">{t.gridClickDetail}</p>
        </button>
        <button type="button" className="kpi kpi-click" onClick={p.onVpnDetail}>
          <div className="k">{vpnProfile ? vpnLabel(vpnProfile.name) : 'VPN'}</div>
          <div className="v">
            {onlineProfile
              ? t.gridVpnOn
              : connectingProfile
                ? t.gridVpnConnecting
                : vpnProfile
                  ? t.gridVpnOff
                  : t.gridVpnNone}
          </div>
          <p>
            {vpnUsers.length
              ? t.gridVpnUsedBy(vpnUsers.map((a) => a.label).join(', '))
              : vpnProfile
                ? vpnProfile.host
                : t.gridVpnAddHint}
          </p>
          <p className="kpi-hint">{t.gridClickDetail}</p>
        </button>
      </div>

      <div className="secttl">{t.gridYourAccounts}</div>

      {ready.length === 0 ? (
        <div className="grid-empty">
          <h4>{t.gridEmptyTitle}</h4>
          <p>{t.gridEmptyBody}</p>
          <button type="button" className="grid-btn primary" onClick={p.onAddAccount}>
            {t.gridAddAccount}
          </button>
        </div>
      ) : (
        <div className="cards">
          {ready.map((a) => {
            const route = p.routeOf(a)
            const today =
              route.todayBytes === null
                ? null
                : route.kind === 'proxy'
                  ? t.gridTodayProxy(fmtBytes(route.todayBytes))
                  : route.kind === 'vpn'
                    ? t.gridTodayVpn(fmtBytes(route.todayBytes))
                    : t.gridTodayData(fmtBytes(route.todayBytes))
            return (
              <article
                key={a.id}
                className="acct"
                style={{ '--route': avatarColorHex(a.avatarColor) } as CSSProperties}
              >
                <div className="name">
                  <span className="acct-name">{a.label}</span>
                  <MenuButton
                    className="grid-iconbtn dots"
                    label="⋮"
                    ariaLabel={t.gridAccountMenu(a.label)}
                    items={accountMenuItems(a, t, p.onAccountAction)}
                  />
                </div>
                <div className="mid">
                  <Avatar account={a} size="card" />
                  <div className="pills">
                    <span className={`pill ${a.asleep ? '' : 'awake'}`}>
                      {a.asleep ? t.gridAsleep : t.gridAwake}
                    </span>
                    <span className="pill route">{route.label}</span>
                  </div>
                </div>
                <div className="meta">
                  {route.ip ? (
                    <>
                      {t.gridLastExitIp} <b>{route.ip}</b>
                      <br />
                    </>
                  ) : null}
                  {today}
                </div>
                <button type="button" className="grid-btn open" onClick={() => p.onOpen(a.id)}>
                  {t.gridOpenChat}
                </button>
              </article>
            )
          })}
        </div>
      )}
    </main>
  )
}

type ChatHeadProps = {
  accounts: Account[]
  active: Account | null
  route: RouteInfo | null
  menuItems: MenuItem[]
  note?: string | null
  onMenuOpen?: (open: boolean) => void
  onBack: () => void
  onSwitch: (id: string) => void
}

export function ChatHead(p: ChatHeadProps): JSX.Element {
  const { t } = useI18n()
  const ready = p.accounts.filter((a) => a.siap)
  const stripRef = useRef<HTMLDivElement>(null)
  return (
    <div className="chathead">
      <button type="button" className="back" onClick={p.onBack}>
        {t.gridBackToClaude}
      </button>
      <div
        className="strip"
        ref={stripRef}
        onWheel={(e) => {
          if (stripRef.current && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
            stripRef.current.scrollLeft += e.deltaY
          }
        }}
      >
        {ready.map((a) => (
          <button
            key={a.id}
            type="button"
            className={p.active && a.id === p.active.id ? 'on' : ''}
            aria-label={t.gridSwitchAccount(a.label)}
            title={a.label}
            onClick={() => p.onSwitch(a.id)}
          >
            <Avatar account={a} size="strip" />
          </button>
        ))}
      </div>
      <div className="who">
        <b>{p.active?.label ?? 'MuseRoom'}</b>
        <span>
          {p.note ?? (p.route ? `${p.route.label}${p.route.ip ? ` · IP ${p.route.ip}` : ''}` : '')}
        </span>
      </div>
      <span className="sp" />
      <MenuButton
        className="grid-iconbtn"
        label="⋮"
        ariaLabel={p.active ? t.gridAccountMenu(p.active.label) : t.gridInfoLabel}
        items={p.menuItems}
        onOpenChange={p.onMenuOpen}
      />
    </div>
  )
}

export function AddAccountDialog({
  onClose,
  onSubmit
}: {
  onClose: () => void
  onSubmit: (name: string) => void
}): JSX.Element {
  const { t } = useI18n()
  const [name, setName] = useState('')
  return (
    <GridDialog title={t.gridAddAccountTitle} onClose={onClose}>
      <p>{t.gridAddAccountBody}</p>
      <label htmlFor="grid-account-name">{t.gridAccountName}</label>
      <input
        id="grid-account-name"
        value={name}
        placeholder={t.gridAccountNameHint}
        autoFocus
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') onSubmit(name.trim())
        }}
      />
      <div className="row">
        <button type="button" className="grid-btn ghost" onClick={onClose}>
          {t.cancel}
        </button>
        <button type="button" className="grid-btn primary" onClick={() => onSubmit(name.trim())}>
          {t.gridAddAccountTitle}
        </button>
      </div>
    </GridDialog>
  )
}

export function AddProxyDialog({
  existingNames,
  onClose,
  onSubmit
}: {
  existingNames: string[]
  onClose: () => void
  /** Melempar pesan error; dialog tetap terbuka dan error tampil di dalamnya. */
  onSubmit: (name: string, apiKey: string) => Promise<void>
}): JSX.Element {
  const { t } = useI18n()
  const [name, setName] = useState('')
  const [apiKey, setApiKey] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const defaultName = (): string => {
    if (!existingNames.includes('Webshare')) return 'Webshare'
    let n = 2
    while (existingNames.includes(`Webshare ${n}`)) n += 1
    return `Webshare ${n}`
  }

  const submit = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    setError(null)
    try {
      await onSubmit(name.trim() || defaultName(), apiKey.trim())
    } catch (err) {
      setError(String(err).replace(/^Error:\s*/, ''))
      setBusy(false)
    }
  }

  return (
    <GridDialog title={t.gridAddProxyTitle} onClose={onClose}>
      <p>{t.gridAddProxyBody}</p>
      <label htmlFor="grid-proxy-key">{t.gridApiKey}</label>
      <input
        id="grid-proxy-key"
        type="password"
        value={apiKey}
        placeholder={t.gridApiKeyHint}
        autoFocus
        autoComplete="off"
        disabled={busy}
        onChange={(e) => setApiKey(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') void submit()
        }}
      />
      <label htmlFor="grid-proxy-name">{t.gridGroupName}</label>
      <input
        id="grid-proxy-name"
        value={name}
        placeholder={defaultName()}
        disabled={busy}
        onChange={(e) => setName(e.target.value)}
      />
      {error ? (
        <div className="grid-dialog-error" role="alert">
          {error}
        </div>
      ) : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={busy} onClick={onClose}>
          {t.cancel}
        </button>
        <button
          type="button"
          className="grid-btn primary"
          disabled={busy || !apiKey.trim()}
          onClick={() => void submit()}
        >
          {busy ? t.gridConnecting : t.gridConnect}
        </button>
      </div>
    </GridDialog>
  )
}


export function ProxyDetailDialog({
  groups,
  onClose,
  onRefresh,
  onRename,
  onRemove,
  onRekey,
  onAdd
}: {
  groups: QuotaGroup[]
  onClose: () => void
  onRefresh: (id: string) => Promise<void>
  onRename: (id: string, name: string) => Promise<void>
  onRemove: (id: string) => Promise<void>
  onRekey: (id: string, apiKey: string) => Promise<void>
  onAdd: () => void
}): JSX.Element {
  const { t } = useI18n()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [editId, setEditId] = useState<string | null>(null)
  const [name, setName] = useState('')
  const [apiKey, setApiKey] = useState('')
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null)
  const run = async (fn: () => Promise<void>): Promise<void> => {
    if (busy) return
    setBusy(true); setError(null)
    try { await fn() } catch (err) { setError(String(err).replace(/^Error:\s*/, '')) } finally { setBusy(false) }
  }
  return (
    <GridDialog title={t.gridProxyDetailTitle} onClose={onClose}>
      {groups.length === 0 ? <p>{t.gridNoGroups}</p> : null}
      <div className="grid-group-list">
        {groups.map((g) => {
          const left = Math.max(0, g.quotaBytes - g.usedBytes)
          const pct = g.quotaBytes > 0 ? Math.min(100, (left / g.quotaBytes) * 100) : 0
          return (
            <div key={g.id} className="grid-group-row">
              <div className="grid-group-head">
                <b>{g.name}</b>
                <span>{t.gridGroupProxies(g.hosts.length)}</span>
              </div>
              <div className="grid-bar"><i style={{ width: `${pct}%` }} /></div>
              <div className="grid-detail">
                <div className="grid-detail-row"><span>{t.gridGroupLeft}</span><b>{g.officialOk ? fmtBytes(left) : '—'}</b></div>
                <div className="grid-detail-row"><span>{t.gridGroupUsed}</span><b>{fmtBytes(g.usedBytes)}</b></div>
                <div className="grid-detail-row"><span>{t.gridGroupQuota}</span><b>{fmtBytes(g.quotaBytes)}</b></div>
                {g.periodEnd ? <div className="grid-detail-row"><span>{t.gridGroupReset}</span><b>{g.periodEnd}</b></div> : null}
                {g.lastError ? <div className="grid-detail-row"><span>!</span><b>{g.lastError}</b></div> : null}
              </div>
              {g.hosts.length ? <p className="grid-hosts">{g.hosts.join(', ')}</p> : null}
              <div className="row grid-group-actions">
                <button type="button" className="grid-btn ghost small" disabled={busy} onClick={() => void run(() => onRefresh(g.id))}>{t.gridRefresh}</button>
                <button type="button" className="grid-btn ghost small" disabled={busy} onClick={() => { setEditId(editId === g.id ? null : g.id); setName(g.name); setApiKey('') }}>{t.gridEdit}</button>
                <button type="button" className="grid-btn ghost small danger" disabled={busy} onClick={() => {
                  if (confirmDelete === g.id) { setConfirmDelete(null); void run(() => onRemove(g.id)) } else setConfirmDelete(g.id)
                }}>{confirmDelete === g.id ? `${t.gridDeleteGroup}?` : t.gridDeleteGroup}</button>
              </div>
              {editId === g.id ? (
                <div className="grid-group-edit">
                  <label>{t.gridGroupName}</label>
                  <input value={name} disabled={busy} onChange={(e) => setName(e.target.value)} />
                  <label>{t.gridNewApiKey}</label>
                  <input type="password" value={apiKey} autoComplete="off" disabled={busy} onChange={(e) => setApiKey(e.target.value)} />
                  <div className="row">
                    <button type="button" className="grid-btn ghost small" disabled={busy || !name.trim()} onClick={() => void run(async () => { await onRename(g.id, name.trim()); setEditId(null) })}>{t.gridSave}</button>
                    <button type="button" className="grid-btn ghost small" disabled={busy || !apiKey.trim()} onClick={() => void run(async () => { await onRekey(g.id, apiKey.trim()); setEditId(null) })}>{t.gridRekey}</button>
                  </div>
                </div>
              ) : null}
            </div>
          )
        })}
      </div>
      {error ? <div className="grid-dialog-error" role="alert">{error}</div> : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={busy} onClick={onAdd}>{t.gridAddProxy}</button>
        <button type="button" className="grid-btn primary" disabled={busy} onClick={onClose}>{t.close}</button>
      </div>
    </GridDialog>
  )
}

export function AddVpnDialog({
  vps,
  statuses,
  onClose,
  onSave,
  onConnect,
  onDisconnect,
  onDelete
}: {
  vps: VpsState
  statuses: Record<string, VpsTunnelStatus>
  onClose: () => void
  onSave: (input: VpsInput, secret?: string) => Promise<void>
  onConnect: (id: string) => Promise<void>
  onDisconnect: (id: string) => Promise<void>
  onDelete: (id: string) => Promise<void>
}): JSX.Element {
  const { t } = useI18n()
  const [name, setName] = useState('')
  const [conf, setConf] = useState('')
  const [negara, setNegara] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null)
  const [editId, setEditId] = useState<string | null>(null)
  const confFileRef = useRef<HTMLInputElement>(null)

  const run = async (fn: () => Promise<void>): Promise<void> => {
    if (busy) return
    setBusy(true)
    setError(null)
    setNote(null)
    try {
      await fn()
    } catch (err) {
      setError(String(err).replace(/^Error:\s*/, ''))
    } finally {
      setBusy(false)
    }
  }

  const save = (): Promise<void> =>
    run(async () => {
      await onSave(
        {
          id: editId,
          name: name.trim(),
          mode: 'wireguard',
          localPort: 0,
          negara: negara.trim().toUpperCase()
        },
        conf || undefined
      )
      setNote(t.gridVpnSaved(name.trim()))
      setEditId(null)
      setName('')
      setConf('')
      setNegara('')
    })

  return (
    <GridDialog title={t.gridAddVpnTitle} onClose={onClose}>
      <p>{t.gridAddVpnBody}</p>

      {vps.profiles.length ? (
        <>
          <label>{t.gridExistingProfiles}</label>
          <div className="grid-profile-list">
            {vps.profiles.map((pr) => {
              const st = statuses[pr.id]
              const online = st?.state === 'online'
              return (
                <div key={pr.id} className="grid-profile-row">
                  <span className="grid-profile-main">
                    <b>{pr.name}</b>
                    <small>
                      WireGuard · {pr.host}
                      {st?.state === 'error' && st.error ? ` · ${st.error}` : ''}
                    </small>
                  </span>
                  <span className={`pill ${online ? 'awake' : ''}`}>
                    {online
                      ? t.gridVpnOn
                      : st?.state === 'connecting'
                        ? t.gridVpnConnecting
                        : t.gridVpnOff}
                  </span>
                  {online || st?.state === 'connecting' ? (
                    <button
                      type="button"
                      className="grid-btn ghost small"
                      disabled={busy}
                      onClick={() => void run(() => onDisconnect(pr.id))}
                    >
                      {t.gridDisconnect}
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="grid-btn ghost small"
                      disabled={busy}
                      onClick={() => void run(() => onConnect(pr.id))}
                    >
                      {t.gridConnect}
                    </button>
                  )}
                  <button
                    type="button"
                    className="grid-btn ghost small"
                    disabled={busy}
                    onClick={() => {
                      setEditId(pr.id)
                      setName(pr.name)
                      setConf('')
                      setNegara(pr.negara)
                    }}
                  >
                    {t.gridEdit}
                  </button>
                  <button
                    type="button"
                    className="grid-btn ghost small danger"
                    disabled={busy}
                    onClick={() => {
                      if (confirmDelete === pr.id) {
                        setConfirmDelete(null)
                        void run(() => onDelete(pr.id))
                      } else {
                        setConfirmDelete(pr.id)
                      }
                    }}
                  >
                    {confirmDelete === pr.id ? `${t.gridDeleteProfile}?` : t.gridDeleteProfile}
                  </button>
                </div>
              )
            })}
          </div>
        </>
      ) : null}

      <label htmlFor="grid-vpn-name">{t.gridProfileName}</label>
      <input
        id="grid-vpn-name"
        value={name}
        placeholder={t.gridProfileNameHint}
        autoFocus
        disabled={busy}
        onChange={(e) => setName(e.target.value)}
      />
      <label htmlFor="grid-vpn-conf">{t.gridWgConf}</label>
      <textarea
        id="grid-vpn-conf"
        value={conf}
        placeholder={editId ? t.gridWgConfKeep : t.gridWgConfHint}
        rows={7}
        autoComplete="off"
        disabled={busy}
        onChange={(e) => setConf(e.target.value)}
      />
      <div className="row">
        <button type="button" className="grid-btn ghost small" disabled={busy} onClick={() => confFileRef.current?.click()}>
          {t.gridWgPickFile}
        </button>
      </div>
      <input
        ref={confFileRef}
        type="file"
        accept=".conf,text/plain"
        hidden
        onChange={(e) => {
          const file = e.target.files?.[0]
          e.target.value = ''
          if (!file) return
          void file.text().then((text) => {
            setConf(text)
            if (!name.trim()) setName(file.name.replace(/\.conf$/i, ''))
          })
        }}
      />
      <label htmlFor="grid-vpn-country">{t.gridCountry}</label>
      <input
        id="grid-vpn-country"
        value={negara}
        maxLength={2}
        disabled={busy}
        onChange={(e) => setNegara(e.target.value)}
      />
      {error ? (
        <div className="grid-dialog-error" role="alert">
          {error}
        </div>
      ) : null}
      {note ? (
        <div className="grid-dialog-note" role="status">
          {note}
        </div>
      ) : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={busy} onClick={onClose}>
          {t.close}
        </button>
        {editId ? (
          <button type="button" className="grid-btn ghost" disabled={busy} onClick={() => { setEditId(null); setName(''); setConf('') }}>
            {t.gridCancelEdit}
          </button>
        ) : null}
        <button
          type="button"
          className="grid-btn primary"
          disabled={busy || !name.trim() || (!editId && !conf.trim())}
          onClick={() => void save()}
        >
          {busy ? t.gridSaving : t.gridSaveVpn}
        </button>
      </div>
    </GridDialog>
  )
}

export function RenameDialog({
  account,
  onClose,
  onSave
}: {
  account: Account
  onClose: () => void
  onSave: (label: string) => Promise<void>
}): JSX.Element {
  const { t } = useI18n()
  const [name, setName] = useState(account.label)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const save = async (): Promise<void> => {
    if (!name.trim() || busy) return
    setBusy(true)
    try {
      await onSave(name.trim())
      onClose()
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }
  return (
    <GridDialog title={t.gridRenameTitle} onClose={onClose}>
      <label htmlFor="grid-rename">{t.gridAccountName}</label>
      <input
        id="grid-rename"
        value={name}
        autoFocus
        disabled={busy}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') void save()
        }}
      />
      {error ? <div className="grid-dialog-error" role="alert">{error}</div> : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={busy} onClick={onClose}>
          {t.cancel}
        </button>
        <button type="button" className="grid-btn primary" disabled={busy || !name.trim()} onClick={() => void save()}>
          {t.gridSave}
        </button>
      </div>
    </GridDialog>
  )
}

export function TzDialog({
  account,
  tzOptions,
  tzAuto,
  localeOptions,
  localeAuto,
  onClose,
  onSave
}: {
  account: Account
  tzOptions: TimezoneOption[]
  tzAuto: string | null
  localeOptions: string[]
  localeAuto: string | null
  onClose: () => void
  onSave: (timezone: string, locale: string) => Promise<void>
}): JSX.Element {
  const { t } = useI18n()
  const [tz, setTz] = useState(account.timezone || '')
  const [locale, setLocale] = useState(account.locale || '')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const save = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    try {
      await onSave(tz, locale)
      onClose()
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }
  return (
    <GridDialog title={t.gridTzTitle} onClose={onClose}>
      <p>{t.gridTzBody}</p>
      <label htmlFor="grid-tz">{t.gridDetailTimezone}</label>
      <TimezoneSelect
        id="grid-tz"
        value={tz}
        options={tzOptions}
        autoZone={tzAuto}
        disabled={busy}
        onChange={setTz}
      />
      <label htmlFor="grid-locale">{t.gridDetailLocale}</label>
      <select id="grid-locale" value={locale} disabled={busy} onChange={(e) => setLocale(e.target.value)}>
        <option value="">{`${t.gridAuto}${localeAuto ? ` · ${localeAuto}` : ''}`}</option>
        {localeOptions.map((loc) => (
          <option key={loc} value={loc}>
            {loc}
          </option>
        ))}
      </select>
      {error ? <div className="grid-dialog-error" role="alert">{error}</div> : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={busy} onClick={onClose}>
          {t.cancel}
        </button>
        <button type="button" className="grid-btn primary" disabled={busy} onClick={() => void save()}>
          {t.gridSave}
        </button>
      </div>
    </GridDialog>
  )
}

export function AvatarDialog({
  account,
  onClose,
  onColor,
  onPhoto,
  onRemovePhoto
}: {
  account: Account
  onClose: () => void
  onColor: (color: string) => Promise<void>
  onPhoto: (file: File) => Promise<void>
  onRemovePhoto: () => Promise<void>
}): JSX.Element {
  const { t } = useI18n()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const fileRef = useRef<HTMLInputElement>(null)
  const run = async (fn: () => Promise<void>): Promise<void> => {
    if (busy) return
    setBusy(true)
    setError(null)
    try {
      await fn()
    } catch (err) {
      setError(String(err))
    } finally {
      setBusy(false)
    }
  }
  return (
    <GridDialog title={t.gridAvatarTitle} onClose={onClose}>
      <label>{t.gridAvatarColor}</label>
      <div className="grid-swatches">
        {AVATAR_COLOR_IDS.map((color) => (
          <button
            key={color}
            type="button"
            className={`grid-swatch ${account.avatarColor === color ? 'on' : ''}`}
            style={{ background: AVATAR_COLOR_HEX[color] }}
            aria-label={color}
            disabled={busy}
            onClick={() => void run(() => onColor(color))}
          />
        ))}
      </div>
      <div className="row grid-avatar-actions">
        <button
          type="button"
          className="grid-btn ghost"
          disabled={busy}
          onClick={() => fileRef.current?.click()}
        >
          {t.gridAvatarPhotoPick}
        </button>
        {account.avatarPhoto ? (
          <button type="button" className="grid-btn ghost" disabled={busy} onClick={() => void run(onRemovePhoto)}>
            {t.gridAvatarPhotoRemove}
          </button>
        ) : null}
      </div>
      <input
        ref={fileRef}
        type="file"
        accept="image/*"
        hidden
        onChange={(e) => {
          const file = e.target.files?.[0]
          e.target.value = ''
          if (file) void run(() => onPhoto(file))
        }}
      />
      {error ? <div className="grid-dialog-error" role="alert">{error}</div> : null}
      <div className="row">
        <button type="button" className="grid-btn primary" disabled={busy} onClick={onClose}>
          {t.close}
        </button>
      </div>
    </GridDialog>
  )
}

export function DetailDialog({
  account,
  route,
  proxyEntry,
  tzEffective,
  localeEffective,
  onClose
}: {
  account: Account
  route: RouteInfo
  proxyEntry: ProxyEntryView | null
  tzEffective: string | null
  localeEffective: string | null
  onClose: () => void
}): JSX.Element {
  const { t } = useI18n()
  const rows: [string, string][] = [
    [t.gridDetailRoute, route.label],
    ...(route.ip ? [[t.gridLastExitIp, route.ip] as [string, string]] : []),
    ...(proxyEntry
      ? [[t.gridProxyWebshare, `${proxyEntry.host}:${proxyEntry.port}`] as [string, string]]
      : []),
    [t.gridDetailLogin, account.loggedIn ? t.gridDetailLoggedIn : t.gridDetailLoggedOut],
    ...(account.email ? [[t.gridDetailEmail, account.email] as [string, string]] : []),
    [t.gridDetailTimezone, account.timezone || tzEffective || t.gridAuto],
    [t.gridDetailLocale, account.locale || localeEffective || t.gridAuto],
    ...(account.lastOpenedAt
      ? [[t.gridDetailLastOpened, new Date(account.lastOpenedAt).toLocaleString()] as [string, string]]
      : []),
    ...(account.usage
      ? [
          [
            t.gridDetailUsage,
            `${account.usage.plan} · ${account.usage.usedLabel ?? `${Math.round(account.usage.percentUsed)}%`}`
          ] as [string, string]
        ]
      : [])
  ]
  return (
    <GridDialog title={`${t.gridDetailTitle} — ${account.label}`} onClose={onClose}>
      <div className="grid-detail">
        {rows.map(([k, v]) => (
          <div key={k} className="grid-detail-row">
            <span>{k}</span>
            <b>{v}</b>
          </div>
        ))}
      </div>
      <div className="row">
        <button type="button" className="grid-btn primary" onClick={onClose}>
          {t.close}
        </button>
      </div>
    </GridDialog>
  )
}

export function SpeedDialog({
  account,
  onClose,
  run
}: {
  account: Account
  onClose: () => void
  run: () => Promise<string>
}): JSX.Element {
  const { t } = useI18n()
  const [result, setResult] = useState<string | null>(null)
  const started = useRef(false)
  useEffect(() => {
    if (started.current) return
    started.current = true
    run()
      .then(setResult)
      .catch((err) => setResult(String(err).replace(/^Error:\s*/, '')))
  }, [run])
  return (
    <GridDialog title={`${t.gridSpeedTitle} — ${account.label}`} onClose={onClose}>
      <p role="status">{result ?? t.gridSpeedRunning}</p>
      <div className="row">
        <button type="button" className="grid-btn primary" onClick={onClose}>
          {t.close}
        </button>
      </div>
    </GridDialog>
  )
}

export function AboutDialog({ version, onClose }: { version: string; onClose: () => void }): JSX.Element {
  const { t } = useI18n()
  const [note, setNote] = useState<string | null>(null)
  const [url, setUrl] = useState('')
  const [checking, setChecking] = useState(false)
  const check = async (): Promise<void> => {
    setChecking(true)
    setNote(null)
    setUrl('')
    try {
      const res = await window.muse.checkUpdate()
      if (!res.ok) setNote(res.reason ?? t.updateNone)
      else if (!res.latest) setNote(t.updateNone)
      else if (res.updateAvailable) {
        setNote(t.updateAvailableText(res.latest))
        setUrl(res.url ?? '')
      } else setNote(t.updateLatest(res.current))
    } catch (err) {
      setNote(String(err))
    } finally {
      setChecking(false)
    }
  }
  return (
    <GridDialog title={t.about} onClose={onClose}>
      <p>
        <b>{t.gridVersion(version || '-')}</b>
        <br />
        {t.gridAboutBody}
      </p>
      {note ? (
        <div className="grid-dialog-note" role="status">
          {note}
          {url ? (
            <>
              {' '}
              <button type="button" className="grid-link" onClick={() => void window.muse.openExternal(url)}>
                {t.updateOpen} ↗
              </button>
            </>
          ) : null}
        </div>
      ) : null}
      <div className="row">
        <button type="button" className="grid-btn ghost" disabled={checking} onClick={() => void check()}>
          {checking ? t.updateChecking : t.updateCheck}
        </button>
        <button type="button" className="grid-btn primary" onClick={onClose}>
          {t.close}
        </button>
      </div>
    </GridDialog>
  )
}
