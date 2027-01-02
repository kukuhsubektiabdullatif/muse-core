import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Account, SlotStatus, TimezoneOption, VpsState, VpsTunnelStatus } from '../types'
import { SLOT_STATUSES } from '../types'
import { useI18n } from '../I18nContext'
import { TimezoneSelect } from './TimezoneSelect'
import { formatClock } from '../timezone'
import { AVATAR_COLOR_IDS, AVATAR_COLOR_HEX, avatarColorHex, avatarImage, fileToJpegDataUrl, initialOf } from '../avatar'
import { cleanEmail, findEmailConflict, isValidEmail, slotNumber } from '../email'

type Props = {
  accounts: Account[]
  /** Account ids that currently have an open Muse window or tab. */
  openIds: Set<string>
  /** Account shown/active in the main view (highlighted card). */
  activeId?: string | null
  /** Account to open the detail for (jump from the session monitor). */
  focusId?: string | null
  onFocusConsumed?: () => void
  onAccounts: (accounts: Account[]) => void
  /** "+ Add account" now lives inside this panel (sidebar cards removed). */
  onAdd: () => void
  adding: boolean
  /** Card click: open the account (tab / focus). */
  onShow: (id: string) => void
  /** ⧉: standalone Muse window. */
  onOpenWindow: (id: string) => void
  /** ✕ / detail delete: asks for confirmation (parent owns the dialog). */
  onRemove: (id: string) => void
  /** ☾/☀: sleep/wake the account's views. */
  onToggleSleep: (id: string) => void
  /** Inline rename (double-click name / ✎). */
  onCommitEdit: (id: string, label: string) => void
  /** VPS profiles + live statuses (assign a VPS profile to an account). */
  vps: VpsState
  vpsStatuses: Record<string, VpsTunnelStatus>
  onVps: (next: VpsState) => void
  onVpsStatuses: () => void
  /** "World time" dropdown options. */
  tzOptions: TimezoneOption[]
  /** Account id -> automatic zone (route country), when known. */
  tzAuto: Record<string, string>
  localeOptions: string[]
  localeAuto: Record<string, string>
  localeEffective: Record<string, string>
  onClose: () => void
}

type StatusFilter = '' | SlotStatus
type SessionFilter = 'all' | 'focal' | 'login'
type ViewMode = 'grid' | 'list'
type SortMode = 'name' | 'activity' | 'usage'
/** Patch sent to `accounts_update`; empty string clears a manual field. */
type SlotPatch = {
  label?: string
  email?: string
  avatarColor?: string
  avatarPhoto?: string
  statusManual?: SlotStatus | ''
  loggedIn?: boolean
  focal?: boolean
  timezone?: string
  locale?: string
}

const PAGE_SIZE = 48

/** Effective status label for a slot row. */
function effectiveStatus(account: Account): SlotStatus {
  if (account.statusManual) return account.statusManual
  if (account.loggedIn) return 'aktif'
  return 'belum_login'
}

/**
 * Fitur #3 — Slot akun ("Akun" screen).
 *
 * Every account gets a slot: avatar colour (8 swatches) or a custom JPEG photo
 * (≤ 256 KB, replaced/removed), manual status (Aktif / Daftar tunggu / Belum
 * login) with Mark logged in / Mark logged out, one monitored (focal) account,
 * search (Ctrl+F), status filter, grid / compact list toggle, 48-per-page
 * pagination, and a slot detail view (session status, last opened, VPS route,
 * edit name/colour/photo; delete is blocked while the account has an open
 * window/tab).
 */
export function SlotPanel({
  accounts,
  openIds,
  activeId,
  focusId,
  onFocusConsumed,
  onAccounts,
  onAdd,
  adding,
  onShow,
  onOpenWindow,
  onRemove,
  onToggleSleep,
  onCommitEdit,
  vps,
  vpsStatuses,
  onVps,
  onVpsStatuses,
  tzOptions,
  tzAuto,
  localeOptions,
  localeAuto,
  localeEffective,
  onClose
}: Props): JSX.Element {
  const { t, lang } = useI18n()
  const [vpsPick, setVpsPick] = useState('')
  const [vpsLock, setVpsLock] = useState(false)
  const [vpsNote, setVpsNote] = useState<string | null>(null)
  const [now, setNow] = useState(() => new Date())

  // Live clock for the per-account timezone rows.
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000)
    return () => window.clearInterval(timer)
  }, [])
  const [search, setSearch] = useState('')
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('')
  const [sessionFilter, setSessionFilter] = useState<SessionFilter>('all')
  const [sortMode, setSortMode] = useState<SortMode>('name')
  const [viewMode, setViewMode] = useState<ViewMode>('grid')
  const [page, setPage] = useState(1)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [draftName, setDraftName] = useState('')
  const [draftEmail, setDraftEmail] = useState('')
  /** Duplicate-email feedback for the slot detail (exact = blocked, alias = warning). */
  const [emailNote, setEmailNote] = useState<
    { kind: 'ok' | 'err' | 'warn'; text: string; jumpId?: string } | null
  >(null)
  /** Inline rename on a card/row (same interaction the sidebar card had). */
  const [editingId, setEditingId] = useState<string | null>(null)
  const [editLabel, setEditLabel] = useState('')
  /** Account ids with a hidden background monitor tab running (session data). */
  const [monitoredIds, setMonitoredIds] = useState<string[]>([])
  const [usageBusy, setUsageBusy] = useState(false)
  const searchRef = useRef<HTMLInputElement>(null)

  const monitored = useMemo(() => new Set(monitoredIds), [monitoredIds])

  // Session monitor data lives on the account cards now: poll the hidden
  // background monitor tabs while this panel is open.
  useEffect(() => {
    const sync = (): void => {
      window.muse.monitoredAccountIds().then(setMonitoredIds).catch(() => undefined)
    }
    sync()
    const timer = window.setInterval(sync, 2500)
    return () => window.clearInterval(timer)
  }, [])

  const selected = useMemo(
    () => (selectedId ? accounts.find((a) => a.id === selectedId) ?? null : null),
    [accounts, selectedId]
  )

  const profileName = (id: string | null | undefined): string => {
    if (!id) return ''
    return vps.profiles.find((p) => p.id === id)?.name ?? id
  }

  /** Effective route label, same priority as `route::choose_route`:
   *  VPS tunnel online → VPS; otherwise pool proxy; otherwise direct. */
  const connectionLabel = (account: Account): string => {
    if (account.vpsId && vpsStatuses[account.vpsId]?.state === 'online') return t.slotViaVps
    return account.proxyId ? t.slotViaProxy : t.slotViaDirect
  }

  // Follow the selected account's VPS binding in the detail slash editor.
  useEffect(() => {
    if (!selected) return
    setVpsPick(selected.vpsId ?? '')
    const bound = vps.profiles.find((p) => p.id === selected.vpsId)
    setVpsLock(bound?.lockAt === selected.id)
    setVpsNote(null)
  }, [selected?.id, selected?.vpsId, vps.profiles])

  /** Applies (or clears) the account's VPS profile (+ lock like the pool). */
  const applyVps = async (): Promise<void> => {
    if (!selected || busy) return
    setBusy(true)
    setVpsNote(null)
    try {
      const res = await window.muse.assignAccountVps(selected.id, vpsPick || null, !!vpsPick && vpsLock)
      if (!res.ok) {
        setVpsNote(
          res.reason === 'held'
            ? t.changeVpsHeld
            : res.reason === 'missing-vps'
              ? t.changeVpsEmpty
              : t.changeVpsPick
        )
        return
      }
      onVps(res.vps)
      onAccounts(accounts.map((a) => (a.id === res.account.id ? res.account : a)))
      setVpsNote(vpsPick ? t.changeVpsAssigned : t.changeVpsReleased)
      onVpsStatuses()
    } catch (err) {
      setVpsNote(String(err))
    } finally {
      setBusy(false)
    }
  }

  // Jump from the session monitor: open that account's slot detail directly.
  useEffect(() => {
    if (!focusId) return
    setSelectedId(focusId)
    onFocusConsumed?.()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusId])

  useEffect(() => {
    if (selected) setDraftName(selected.label)
  }, [selected?.id, selected?.label])

  useEffect(() => {
    if (selected) {
      setDraftEmail(selected.email ?? '')
      setEmailNote(null)
    }
  }, [selected?.id, selected?.email])

  // Ctrl/Cmd+F focuses the search box while the Akun screen is open.
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault()
        searchRef.current?.focus()
        searchRef.current?.select()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const apply = useCallback(
    async (id: string, patch: SlotPatch, okText?: string): Promise<void> => {
      setBusy(true)
      setNote(null)
      try {
        const updated = await window.muse.updateAccount(id, patch as Partial<Account>)
        if (!updated) return
        // Refetch: setting focal clears the previous monitored account too.
        onAccounts(await window.muse.listAccounts())
        if (okText) setNote({ kind: 'ok', text: okText })
      } catch (err) {
        setNote({ kind: 'err', text: String(err) })
      } finally {
        setBusy(false)
      }
    },
    [onAccounts]
  )

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase()
    const rows = accounts.filter((a) => {
      if (statusFilter && effectiveStatus(a) !== statusFilter) return false
      if (sessionFilter === 'focal' && !a.focal) return false
      if (sessionFilter === 'login' && !a.loggedIn) return false
      if (
        q &&
        !a.label.toLowerCase().includes(q) &&
        !a.id.toLowerCase().includes(q) &&
        !(a.email ?? '').toLowerCase().includes(q)
      )
        return false
      return true
    })
    return rows.sort((a, b) => {
      if (sortMode === 'activity') {
        const ms = (acc: Account): number => {
          const iso = acc.lastActivityAt || acc.lastOpenedAt
          const v = iso ? new Date(iso).getTime() : 0
          return Number.isNaN(v) ? 0 : v
        }
        const diff = ms(b) - ms(a)
        if (diff !== 0) return diff
      }
      if (sortMode === 'usage') {
        // Most quota remaining first (lowest percentUsed), unknown last.
        const pct = (acc: Account): number => (acc.usage ? Number(acc.usage.percentUsed) || 0 : Number.POSITIVE_INFINITY)
        const diff = pct(a) - pct(b)
        if (diff !== 0) return diff
      }
      return a.label.localeCompare(b.label)
    })
  }, [accounts, search, statusFilter, sessionFilter, sortMode])

  const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE))
  const safePage = Math.min(page, totalPages)
  useEffect(() => {
    setPage(1)
  }, [search, statusFilter, sessionFilter, sortMode])
  const pageRows = filtered.slice((safePage - 1) * PAGE_SIZE, safePage * PAGE_SIZE)

  const statusLabel = (status: SlotStatus): string =>
    status === 'aktif' ? t.slotStatusAktif : status === 'daftar_tunggu' ? t.slotStatusWaitlist : t.slotStatusNotLoggedIn

  const fmtTime = (iso: string | null | undefined): string => {
    if (!iso) return '—'
    const d = new Date(iso)
    if (Number.isNaN(d.getTime())) return iso
    return d.toLocaleString(lang === 'en' ? 'en-GB' : 'id-ID', {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit'
    })
  }

  const toggleFocal = useCallback(
    async (account: Account, event?: React.MouseEvent): Promise<void> => {
      event?.stopPropagation()
      await apply(
        account.id,
        { focal: !account.focal },
        !account.focal ? t.slotFocalOn(account.label) : t.slotFocalOff
      )
    },
    [apply, t]
  )

  const pickPhoto = async (account: Account, e: React.ChangeEvent<HTMLInputElement>): Promise<void> => {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file) return
    try {
      const dataUrl = await fileToJpegDataUrl(file, 256 * 1024)
      await apply(account.id, { avatarPhoto: dataUrl }, t.slotPhotoSaved)
    } catch {
      setNote({ kind: 'err', text: t.slotPhotoInvalid })
    }
  }

  const removePhoto = async (account: Account): Promise<void> => {
    await apply(account.id, { avatarPhoto: '' }, t.slotPhotoRemoved)
  }

  const setManualStatus = async (account: Account, status: SlotStatus | ''): Promise<void> => {
    await apply(account.id, { statusManual: status }, status ? t.slotStatusSaved : t.slotStatusAuto)
  }

  const markLogin = async (account: Account, loggedIn: boolean): Promise<void> => {
    await apply(account.id, { loggedIn, statusManual: '' }, loggedIn ? t.slotMarkedLoggedIn : t.slotMarkedLoggedOut)
  }

  const commitName = async (account: Account): Promise<void> => {
    const next = draftName.trim()
    if (!next || next === account.label) return
    await apply(account.id, { label: next }, t.slotNameSaved)
  }

  /**
   * Saves the slot email: an exact duplicate of another slot is blocked with a
   * jump link; a Gmail alias variant is saved but flagged as a warning.
   */
  const commitEmail = async (account: Account): Promise<void> => {
    const next = cleanEmail(draftEmail)
    if (next === cleanEmail(account.email ?? '')) return
    if (next && !isValidEmail(next)) {
      setEmailNote({ kind: 'err', text: t.slotEmailInvalid })
      return
    }
    const conflict = findEmailConflict(accounts, next, account.id)
    if (conflict?.kind === 'exact') {
      setEmailNote({
        kind: 'err',
        text: t.slotEmailTaken(conflict.account.label, slotNumber(conflict.slot)),
        jumpId: conflict.account.id
      })
      return
    }
    setBusy(true)
    setNote(null)
    try {
      const updated = await window.muse.updateAccount(account.id, { email: next })
      if (!updated) return
      onAccounts(await window.muse.listAccounts())
      if (conflict?.kind === 'alias') {
        setEmailNote({
          kind: 'warn',
          text: t.slotEmailAlias(conflict.account.label, slotNumber(conflict.slot)),
          jumpId: conflict.account.id
        })
      } else {
        setEmailNote({ kind: 'ok', text: t.slotEmailSaved })
      }
    } catch (err) {
      setEmailNote({ kind: 'err', text: String(err).replace(/^Error:\s*/, '') })
    } finally {
      setBusy(false)
    }
  }

  const cycleColor = async (account: Account, direction: 1 | -1, event?: React.MouseEvent): Promise<void> => {
    event?.stopPropagation()
    const index = Math.max(0, AVATAR_COLOR_IDS.indexOf(account.avatarColor as (typeof AVATAR_COLOR_IDS)[number]))
    const next = AVATAR_COLOR_IDS[(index + direction + AVATAR_COLOR_IDS.length) % AVATAR_COLOR_IDS.length]
    await apply(account.id, { avatarColor: next })
  }

  const renderAvatar = (account: Account, sizeClass: string): JSX.Element => {
    const image = avatarImage(account)
    return (
      <span
        className={`slot-avatar ${sizeClass}`}
        style={{ background: avatarColorHex(account.avatarColor) }}
      >
        {image ? <img src={image} alt={account.label} /> : <span>{initialOf(account.label)}</span>}
        {account.focal ? <span className="slot-focal-badge" title={t.slotFocalTitle}>★</span> : null}
        {account.unread > 0 ? (
          <span className={`slot-unread-badge ${account.unread > 99 ? 'wide' : ''}`} title={t.unreadTooltip(account.unread)}>
            {account.unread > 99 ? '99+' : account.unread}
          </span>
        ) : null}
      </span>
    )
  }

  const startInlineEdit = (account: Account, event: React.MouseEvent): void => {
    event.stopPropagation()
    setEditingId(account.id)
    setEditLabel(account.label)
  }

  const commitInlineEdit = async (account: Account): Promise<void> => {
    const next = editLabel.trim()
    setEditingId(null)
    if (!next || next === account.label) return
    await apply(account.id, { label: next }, t.slotNameSaved)
    onCommitEdit(account.id, next)
  }

  /** Card/row actions shared by grid and list: sleep/wake, window, rename, delete. */
  const renderCardActions = (account: Account): JSX.Element => (
    <div className="slot-card-actions" onClick={(e) => e.stopPropagation()}>
      <button
        type="button"
        title={account.asleep ? t.wake : t.sleep}
        aria-label={account.asleep ? t.wake : t.sleep}
        className={account.asleep ? 'awake' : ''}
        onClick={() => onToggleSleep(account.id)}
      >
        {account.asleep ? '☀' : '☾'}
      </button>
      <button type="button" title={t.rename} aria-label={t.rename} onClick={(e) => startInlineEdit(account, e)}>
        ✎
      </button>
      <button type="button" title={t.openWindow} aria-label={t.openWindow} onClick={() => onOpenWindow(account.id)}>
        ⧉
      </button>
      <button type="button" title={t.slotDetailShortcut} aria-label={t.slotDetailShortcut} onClick={() => setSelectedId(account.id)}>
        ⋯
      </button>
      <button type="button" title={t.removeAccount} aria-label={t.removeAccount} className="danger" onClick={() => onRemove(account.id)}>
        ✕
      </button>
    </div>
  )

  /** Inline editable name (double-click / ✎) used by grid and list. */
  const renderName = (account: Account, className: string): JSX.Element => {
    if (editingId === account.id) {
      return (
        <input
          className={`slot-name-input ${className}`}
          value={editLabel}
          maxLength={60}
          autoFocus
          onClick={(e) => e.stopPropagation()}
          onMouseDown={(e) => e.stopPropagation()}
          onChange={(e) => setEditLabel(e.target.value)}
          onKeyDown={(e) => {
            e.stopPropagation()
            if (e.key === 'Enter') void commitInlineEdit(account)
            if (e.key === 'Escape') setEditingId(null)
          }}
          onBlur={() => void commitInlineEdit(account)}
        />
      )
    }
    return (
      <div
        className={className}
        title={`${account.label} — ${t.renameHint}`}
        onClick={(e) => e.stopPropagation()}
        onDoubleClick={(e) => startInlineEdit(account, e)}
      >
        {account.label}
      </div>
    )
  }

  const openDetail = (account: Account): void => setSelectedId(account.id)

  /** Session status label shown on every card (Session monitor merged in). */
  const sessionLabel = (account: Account): string =>
    account.asleep ? t.asleepStatus : account.loggedIn ? t.statusLoggedIn : t.statusLoggedOut

  const refreshUsage = async (): Promise<void> => {
    if (usageBusy) return
    setUsageBusy(true)
    setNote(null)
    try {
      const n = await window.muse.refreshUsage()
      onAccounts(await window.muse.listAccounts())
      setNote({
        kind: n > 0 ? 'ok' : 'err',
        text: n > 0 ? t.usageRefreshed(n) : t.usageEmpty
      })
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setUsageBusy(false)
    }
  }

  const lastActivity = (account: Account): string | null | undefined =>
    account.lastActivityAt || account.lastOpenedAt

  /** Format a unix-seconds reset timestamp (locale date). */
  const fmtReset = (secs: number | null): string => {
    if (!secs) return '—'
    const d = new Date(secs * 1000)
    if (Number.isNaN(d.getTime())) return '—'
    return d.toLocaleDateString(lang === 'en' ? 'en-GB' : 'id-ID', { day: 'numeric', month: 'short' })
  }

  /**
   * Usage / quota block (fitur usage): progress bar of percentUsed, plan label,
   * reset date, server labels, and the additional-tokens row when present.
   */
  const renderUsage = (account: Account): JSX.Element | null => {
    const usage = account.usage
    if (!usage) return null
    const pct = Math.max(0, Math.min(100, Number(usage.percentUsed) || 0))
    const exhausted = usage.quotaStatus === 'EXHAUSTED' || pct >= 100
    const level = exhausted ? 'danger' : pct >= 80 ? 'warn' : 'ok'
    const topupPct =
      usage.topupTotal && usage.topupBalance != null && usage.topupTotal > 0
        ? Math.max(0, Math.min(100, 100 - (usage.topupBalance / usage.topupTotal) * 100))
        : null
    return (
      <div className={`slot-usage ${level}`} title={t.usageUpdated(fmtTime(usage.updatedAt))}>
        <div className="slot-usage-head">
          <span className="slot-usage-label">{t.usageTitle}</span>
          <span className="slot-usage-plan">{usage.plan || '—'}</span>
        </div>
        <div className="slot-usage-bar" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
          <div className="slot-usage-fill" style={{ width: `${pct}%` }} />
        </div>
        <div className="slot-usage-meta">
          <span className="slot-usage-pct">
            {usage.usedLabel || `${Math.round(pct)}%`}
            {exhausted ? ` · ${t.usageExhausted}` : ''}
          </span>
          <span className="slot-usage-resets">
            {usage.statusSubtitle
              ? usage.statusSubtitle
              : usage.resetsAt
                ? `${t.usageResets} ${fmtReset(usage.resetsAt)}`
                : ''}
          </span>
        </div>
        {usage.topupValueLabel || topupPct != null ? (
          <div className="slot-usage-topup">
            <span className="slot-usage-topup-label">{usage.topupLabel || t.usageTokensLeft}</span>
            <span className="slot-usage-topup-value">
              {usage.topupValueLabel || `${Math.round(topupPct ?? 0)}%`}
            </span>
          </div>
        ) : null}
      </div>
    )
  }

  return (
    <section className="slot-panel" aria-label={t.slotTitle}>
      <header className="slot-header">
        <span className="slot-title">{t.slotTitle}</span>
        <div className="slot-head-actions">
          <button type="button" className="proxy-pool-close" title={t.close} aria-label={t.close} onClick={onClose}>
            ✕
          </button>
        </div>
      </header>

      {note ? (
        <div className={`vps-panel-note ${note.kind}`} role="status">
          <span>{note.text}</span>
          <button type="button" className="pool-json-note-close" aria-label={t.close} onClick={() => setNote(null)}>
            ✕
          </button>
        </div>
      ) : null}

      <>
          <div className="slot-toolbar">
            <div className="slot-search-wrap">
              <input
                ref={searchRef}
                type="search"
                className="pool-search slot-search"
                placeholder={t.slotSearchPlaceholder}
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
              <kbd className="slot-kbd">Ctrl+F</kbd>
            </div>
            <select
              aria-label={t.slotFilterStatus}
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value as StatusFilter)}
            >
              <option value="">{t.all}</option>
              {SLOT_STATUSES.map((s) => (
                <option key={s} value={s}>
                  {statusLabel(s)}
                </option>
              ))}
            </select>
            <div className="slot-view-toggle segmented" role="group" aria-label={t.slotViewMode}>
              <button type="button" className={viewMode === 'grid' ? 'active' : ''} onClick={() => setViewMode('grid')}>
                {t.slotViewGrid}
              </button>
              <button type="button" className={viewMode === 'list' ? 'active' : ''} onClick={() => setViewMode('list')}>
                {t.slotViewList}
              </button>
            </div>
            <div className="segmented slot-session-filter" role="group" aria-label={t.monitorTitle}>
              <button
                type="button"
                className={sessionFilter === 'all' ? 'active' : ''}
                aria-pressed={sessionFilter === 'all'}
                onClick={() => setSessionFilter('all')}
              >
                {t.monitorFilterAll}
              </button>
              <button
                type="button"
                className={sessionFilter === 'focal' ? 'active' : ''}
                aria-pressed={sessionFilter === 'focal'}
                onClick={() => setSessionFilter('focal')}
              >
                {t.monitorFilterFocal}
              </button>
              <button
                type="button"
                className={sessionFilter === 'login' ? 'active' : ''}
                aria-pressed={sessionFilter === 'login'}
                onClick={() => setSessionFilter('login')}
              >
                {t.monitorFilterLogin}
              </button>
            </div>
            <button
              type="button"
              className={`pool-import-toggle slot-sort-btn ${sortMode !== 'name' ? 'active' : ''}`}
              title={t.monitorActivityHint}
              aria-label={t.slotSortLabel}
              onClick={() => setSortMode((m) => (m === 'name' ? 'activity' : m === 'activity' ? 'usage' : 'name'))}
            >
              {sortMode === 'activity'
                ? `↓ ${t.monitorOrderActivity}`
                : sortMode === 'usage'
                  ? `↓ ${t.slotSortUsage}`
                  : t.slotSortName}
            </button>
            <span className="slot-toolbar-sep" />
            <button
              type="button"
              className="modal-btn primary slot-add-btn"
              disabled={adding}
              onClick={onAdd}
            >
              <span className="plus">+</span> {adding ? t.adding : t.addAccount}
            </button>
            <button
              type="button"
              className="pool-import-toggle"
              title={t.usageRefresh}
              disabled={usageBusy}
              onClick={() => void refreshUsage()}
            >
              {usageBusy ? t.usageRefreshing : t.usageRefresh}
            </button>
          </div>

          {filtered.length === 0 ? (
            <div className="sidebar-empty slot-empty">
              {accounts.length === 0 ? t.noAccounts : t.slotNoMatch}
            </div>
          ) : viewMode === 'grid' ? (
            <div className="slot-grid">
              {pageRows.map((account) => {
                const status = effectiveStatus(account)
                return (
                  <div
                    key={account.id}
                    role="button"
                    tabIndex={0}
                    className={`slot-card ${account.id === activeId ? 'active' : ''} ${selected?.id === account.id ? 'selected' : ''} ${account.asleep ? 'asleep' : ''}`}
                    onClick={() => {
                      if (editingId !== account.id) onShow(account.id)
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && editingId !== account.id) onShow(account.id)
                    }}
                  >
                    {renderAvatar(account, 'lg')}
                    <div className="slot-card-main">
                      {renderName(account, 'slot-card-name')}
                      {account.email ? (
                        <div className="slot-card-email" title={account.email}>
                          {account.email}
                        </div>
                      ) : null}
                      <div className="slot-card-badges">
                        <span className={`slot-status s-${status}`}>{statusLabel(status)}</span>
                        <span
                          className={`slot-status-dot ${account.asleep ? 'sleep' : account.loggedIn ? 'on' : 'off'}`}
                          title={sessionLabel(account)}
                        />
                        {monitored.has(account.id) ? (
                          <span className="slot-bg-monitor" title={t.slotBgMonitorHint}>
                            ● {t.slotBgMonitor}
                          </span>
                        ) : null}
                      </div>
                      <div className="slot-card-session">
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.slotSessionStatus}</span>
                          <span className="slot-session-value">{sessionLabel(account)}</span>
                        </div>
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.slotLastActivity}</span>
                          <span className="slot-session-value">{fmtTime(lastActivity(account))}</span>
                        </div>
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.slotLastOpened}</span>
                          <span className="slot-session-value">{fmtTime(account.lastOpenedAt)}</span>
                        </div>
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.slotVpsRoute}</span>
                          <span className="slot-session-value">
                            {account.vpsId
                              ? `${profileName(account.vpsId)}${(vpsStatuses[account.vpsId]?.state ?? 'off') === 'online' ? ` · ${t.vpsOnline}` : ''}`
                              : t.slotVpsRouteAuto}
                          </span>
                        </div>
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.slotPoolRoute}</span>
                          <span className="slot-session-value">
                            {connectionLabel(account)}
                          </span>
                        </div>
                        <div className="slot-session-row">
                          <span className="slot-session-label">{t.tzCard}</span>
                          <span className="slot-session-value">
                            {account.timezone || tzAuto[account.id] ? (
                              <span
                                className="slot-tz-clock"
                                title={account.timezone ? account.timezone : `${t.tzAutoShort}: ${tzAuto[account.id] ?? ''}`}
                              >
                                {formatClock(account.timezone || tzAuto[account.id], now)}{localeEffective[account.id] ? ` · ${localeEffective[account.id]}` : ''}
                              </span>
                            ) : (
                              '-'
                            )}
                          </span>
                        </div>
                      </div>
                      {renderUsage(account)}
                    </div>
                    <button
                      type="button"
                      className={`slot-star-btn ${account.focal ? 'on' : ''}`}
                      title={account.focal ? t.slotFocalHintOn : t.slotFocalHintOff}
                      aria-label={t.slotFocal}
                      disabled={busy}
                      onClick={(e) => void toggleFocal(account, e)}
                    >
                      ★
                    </button>
                    {renderCardActions(account)}
                  </div>
                )
              })}
            </div>
          ) : (
            <div className="slot-list">
              {pageRows.map((account) => {
                const status = effectiveStatus(account)
                return (
                  <div
                    key={account.id}
                    className={`slot-row ${account.id === activeId ? 'active' : ''} ${selected?.id === account.id ? 'selected' : ''} ${account.asleep ? 'asleep' : ''}`}
                    onClick={() => {
                      if (editingId !== account.id) onShow(account.id)
                    }}
                  >
                    {renderAvatar(account, 'sm')}
                    {renderName(account, 'slot-row-name')}
                    {account.email ? (
                      <span className="slot-row-email" title={account.email}>
                        {account.email}
                      </span>
                    ) : null}
                    <span className={`slot-status s-${status}`}>{statusLabel(status)}</span>
                    <span className="slot-row-route" title={sessionLabel(account)}>
                      {sessionLabel(account)}
                    </span>
                    <span className="slot-row-route" title={t.slotLastActivity}>
                      {fmtTime(lastActivity(account))}
                    </span>
                    <span className="slot-row-route" title={t.slotLastOpened}>
                      {fmtTime(account.lastOpenedAt)}
                    </span>
                    <span className="slot-row-route" title={t.usageTitle}>
                      {account.usage
                        ? `${account.usage.usedLabel || `${Math.round(account.usage.percentUsed)}%`}${account.usage.quotaStatus === 'EXHAUSTED' ? ` ${t.usageExhausted}` : ''}`
                        : '—'}
                    </span>
                    <span className="slot-row-route">{connectionLabel(account)}</span>
                    <button
                      type="button"
                      className={`slot-star-btn ${account.focal ? 'on' : ''}`}
                      title={account.focal ? t.slotFocalHintOn : t.slotFocalHintOff}
                      aria-label={t.slotFocal}
                      disabled={busy}
                      onClick={(e) => void toggleFocal(account, e)}
                    >
                      ★
                    </button>
                    {renderCardActions(account)}
                  </div>
                )
              })}
            </div>
          )}

          {filtered.length > PAGE_SIZE ? (
            <div className="slot-pagination">
              <button type="button" className="pool-import-toggle" disabled={safePage <= 1} onClick={() => setPage(safePage - 1)}>
                ‹
              </button>
              <span>{t.slotPageOf(safePage, totalPages)}</span>
              <button
                type="button"
                className="pool-import-toggle"
                disabled={safePage >= totalPages}
                onClick={() => setPage(safePage + 1)}
              >
                ›
              </button>
              <span className="dim">{t.slotTotal(filtered.length)}</span>
            </div>
          ) : null}
        </>

      {selected ? (
        <div className="slot-detail-overlay" onMouseDown={(e) => e.target === e.currentTarget && setSelectedId(null)}>
          <div className="slot-detail" role="dialog" aria-modal="true" aria-label={t.slotDetailTitle}>
            <div className="modal-head">
              <div className="modal-title">{t.slotDetailTitle}</div>
              <button
                type="button"
                className="modal-close"
                aria-label={t.close}
                title={t.close}
                onClick={() => setSelectedId(null)}
              >
                ✕
              </button>
            </div>

            <div className="slot-detail-head">
              {renderAvatar(selected, 'xl')}
              <div className="slot-detail-id">
                <div className="slot-detail-name">{selected.label}</div>
                <span className={`slot-status s-${effectiveStatus(selected)}`}>{statusLabel(effectiveStatus(selected))}</span>
                <div className="slot-detail-sub">{selected.id}</div>
              </div>
            </div>

            <div className="slot-detail-section">
              <label className="modal-field-label" htmlFor="slot-detail-name">{t.slotName}</label>
              <div className="slot-inline-row">
                <input
                  id="slot-detail-name"
                  className="modal-input"
                  value={draftName}
                  maxLength={60}
                  onChange={(e) => setDraftName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void commitName(selected)
                  }}
                />
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || !draftName.trim() || draftName.trim() === selected.label}
                  onClick={() => void commitName(selected)}
                >
                  {t.vpsSave}
                </button>
              </div>
            </div>

            <div className="slot-detail-section">
              <label className="modal-field-label" htmlFor="slot-detail-email">{t.slotEmail}</label>
              <div className="slot-inline-row">
                <input
                  id="slot-detail-email"
                  className="modal-input"
                  type="email"
                  value={draftEmail}
                  maxLength={254}
                  placeholder={t.slotEmailPlaceholder}
                  autoComplete="off"
                  spellCheck={false}
                  onChange={(e) => {
                    setDraftEmail(e.target.value)
                    setEmailNote(null)
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void commitEmail(selected)
                  }}
                />
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || cleanEmail(draftEmail) === cleanEmail(selected.email ?? '')}
                  onClick={() => void commitEmail(selected)}
                >
                  {t.vpsSave}
                </button>
              </div>
              <div className="modal-hint">{t.slotEmailHint}</div>
              {emailNote ? (
                <div className={`slot-email-note ${emailNote.kind}`} role="status">
                  <span>{emailNote.text}</span>
                  {emailNote.jumpId ? (
                    <button
                      type="button"
                      className="vps-link"
                      onClick={() => {
                        const target = emailNote.jumpId
                        if (target) setSelectedId(target)
                      }}
                    >
                      {t.slotEmailOpenSlot}
                    </button>
                  ) : null}
                </div>
              ) : null}
            </div>

            <div className="slot-detail-section">
              <div className="modal-field-label">{t.slotAvatarColor}</div>
              <div className="slot-color-row">
                {AVATAR_COLOR_IDS.map((color) => (
                  <button
                    key={color}
                    type="button"
                    className={`slot-color-swatch ${selected.avatarColor === color ? 'active' : ''}`}
                    style={{ background: AVATAR_COLOR_HEX[color] }}
                    title={t.slotColorNames[color] ?? color}
                    aria-label={t.slotColorNames[color] ?? color}
                    aria-pressed={selected.avatarColor === color}
                    disabled={busy}
                    onClick={() => void apply(selected.id, { avatarColor: color })}
                  />
                ))}
              </div>
              <div className="slot-color-nav">
                <button
                  type="button"
                  className="pool-import-toggle"
                  disabled={busy}
                  onClick={(e) => void cycleColor(selected, -1, e)}
                >
                  ‹
                </button>
                <span className="slot-color-name">{t.slotColorNames[selected.avatarColor] ?? selected.avatarColor}</span>
                <button
                  type="button"
                  className="pool-import-toggle"
                  disabled={busy}
                  onClick={(e) => void cycleColor(selected, 1, e)}
                >
                  ›
                </button>
              </div>
            </div>

            <div className="slot-detail-section">
              <div className="modal-field-label">{t.slotPhoto}</div>
              <div className="slot-photo-row">
                <label className="modal-btn ghost slot-file-btn">
                  {selected.avatarPhoto ? t.slotPhotoReplace : t.slotPhotoPick}
                  <input
                    type="file"
                    accept="image/jpeg,image/png,image/webp"
                    disabled={busy}
                    onChange={(e) => void pickPhoto(selected, e)}
                  />
                </label>
                {selected.avatarPhoto ? (
                  <button
                    type="button"
                    className="modal-btn ghost"
                    disabled={busy}
                    onClick={() => void removePhoto(selected)}
                  >
                    {t.slotPhotoRemove}
                  </button>
                ) : null}
              </div>
              <div className="modal-hint">{t.slotPhotoHint}</div>
            </div>

            <div className="slot-detail-section">
              <div className="modal-field-label">{t.slotManualStatus}</div>
              <div className="segmented slot-status-seg" role="radiogroup" aria-label={t.slotManualStatus}>
                {SLOT_STATUSES.map((status) => (
                  <button
                    key={status}
                    type="button"
                    role="radio"
                    aria-checked={selected.statusManual === status}
                    className={selected.statusManual === status ? 'active' : ''}
                    disabled={busy}
                    onClick={() => void setManualStatus(selected, status)}
                  >
                    {statusLabel(status)}
                  </button>
                ))}
                <button
                  type="button"
                  role="radio"
                  aria-checked={!selected.statusManual}
                  className={!selected.statusManual ? 'active' : ''}
                  disabled={busy}
                  onClick={() => void setManualStatus(selected, '')}
                >
                  {t.slotStatusAutoBtn}
                </button>
              </div>
              <div className="slot-login-buttons">
                <button
                  type="button"
                  className="pool-import-toggle"
                  disabled={busy}
                  onClick={() => void markLogin(selected, true)}
                >
                  {t.slotMarkLogin}
                </button>
                <button
                  type="button"
                  className="pool-import-toggle"
                  disabled={busy}
                  onClick={() => void markLogin(selected, false)}
                >
                  {t.slotMarkLogout}
                </button>
              </div>
            </div>

            <div className="slot-detail-section">
              <div className="slot-info-row">
                <span className="slot-info-label">{t.slotSessionStatus}</span>
                <span>
                  {selected.asleep
                    ? t.asleepStatus
                    : selected.loggedIn
                      ? t.statusLoggedIn
                      : t.statusLoggedOut}
                </span>
              </div>
              <div className="slot-info-row">
                <span className="slot-info-label">{t.slotLastOpened}</span>
                <span>{fmtTime(selected.lastOpenedAt)}</span>
              </div>
              <div className="slot-info-row">
                <span className="slot-info-label">{t.slotVpsRoute}</span>
                <span>
                  {selected.vpsId
                    ? `${profileName(selected.vpsId)}${(vpsStatuses[selected.vpsId]?.state ?? 'off') === 'online' ? ` · ${t.vpsOnline}` : ''}`
                    : t.slotVpsRouteAuto}
                </span>
              </div>
              <div className="slot-tz-editor">
                <TimezoneSelect
                  id="slot-timezone"
                  value={selected.timezone || ''}
                  autoZone={tzAuto[selected.id] ?? null}
                  source={
                    selected.vpsId
                      ? `${t.tzSourceVps}: ${profileName(selected.vpsId)}`
                      : selected.proxyId
                        ? t.tzSourceProxy
                        : null
                  }
                  onChange={(next) => void apply(selected.id, { timezone: next }, t.tzSaved)}
                  disabled={busy}
                  options={tzOptions}
                />
              </div>
              <div className="slot-tz-editor">
                <label className="modal-field-label" htmlFor="slot-locale">{t.localeLabel}</label>
                <select
                  id="slot-locale"
                  className="modal-input modal-select"
                  value={selected.locale || ''}
                  disabled={busy}
                  onChange={(e) => void apply(selected.id, { locale: e.target.value }, t.localeSaved)}
                >
                  <option value="">{t.localeAuto}{localeAuto[selected.id] ? ` · ${localeAuto[selected.id]}` : ''}</option>
                  {localeOptions.map((loc) => (
                    <option key={loc} value={loc}>{loc}</option>
                  ))}
                </select>
              </div>
              <div className="slot-vps-editor">
                <label className="modal-field-label" htmlFor="slot-vps-profile">{t.vpsAssignTitle}</label>
                <div className="slot-inline-row">
                  <select
                    id="slot-vps-profile"
                    className="modal-input modal-select"
                    value={vpsPick}
                    disabled={busy}
                    onChange={(e) => {
                      const next = e.target.value
                      setVpsPick(next)
                      setVpsNote(null)
                      const p = vps.profiles.find((pr) => pr.id === next)
                      setVpsLock(p?.lockAt === selected.id)
                    }}
                  >
                    <option value="">{t.changeVpsNone}</option>
                    {vps.profiles
                      .filter((p) => !p.lockAt || p.lockAt === selected.id)
                      .map((p) => {
                        const mLabel =
                          p.mode === 'ssh'
                            ? t.vpsModeSsh
                            : p.mode === 'socks'
                              ? t.vpsModeSocks
                              : p.mode === 'http'
                                ? t.vpsModeHttp
                                : p.mode === 'vless'
                                  ? t.vpsModeVless
                                  : t.vpsModeVmess
                        return (
                          <option key={p.id} value={p.id}>
                            {`${p.name} - ${mLabel} - ${p.host}`}
                          </option>
                        )
                      })}
                  </select>
                </div>
                {vps.profiles.length === 0 ? <div className="modal-hint">{t.changeVpsEmpty}</div> : null}
                {vpsPick ? (
                  <div className="popup-lock-row">
                    <div className="popup-lock-text">
                      <span className="popup-lock-label">{t.changeVpsLock}</span>
                      <span className="popup-lock-hint">{t.changeVpsLockHint}</span>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={vpsLock}
                      aria-label={t.changeVpsLock}
                      className={`popup-switch ${vpsLock ? 'on' : ''}`}
                      disabled={busy}
                      onClick={() => setVpsLock((v) => !v)}
                    >
                      <span className="popup-switch-knob" />
                    </button>
                  </div>
                ) : null}
                <div className="slot-inline-row">
                  <button
                    type="button"
                    className="modal-btn ghost"
                    disabled={
                      busy ||
                      (vpsPick === (selected.vpsId ?? '') &&
                        (vpsPick === '' ||
                          vpsLock ===
                            (vps.profiles.find((p) => p.id === selected.vpsId)?.lockAt === selected.id)))
                    }
                    onClick={() => void applyVps()}
                  >
                    {vpsPick ? t.changeVpsAssign : t.changeVpsRelease}
                  </button>
                </div>
                {vpsNote ? <div className="modal-hint">{vpsNote}</div> : null}
              </div>
              <div className="slot-info-row">
                <span className="slot-info-label">{t.slotEmail}</span>
                <span>{selected.email ? selected.email : '—'}</span>
              </div>
              <div className="slot-info-row">
                <span className="slot-info-label">{t.slotPoolRoute}</span>
                <span>{connectionLabel(selected)}</span>
              </div>
              <div className="slot-info-row">
                <span className="slot-info-label">{t.usageTitle}</span>
                <span>
                  {selected.usage
                    ? `${selected.usage.usedLabel || `${Math.round(selected.usage.percentUsed)}%`} · ${selected.usage.plan || '—'} · ${t.usageUpdated(fmtTime(selected.usage.updatedAt))}`
                    : t.usageEmpty}
                </span>
              </div>
            </div>
            {selected.usage ? <div className="slot-detail-usage">{renderUsage(selected)}</div> : null}

            <div className="slot-detail-actions">
              <button
                type="button"
                className={`modal-btn ${selected.focal ? 'primary' : 'ghost'}`}
                disabled={busy}
                onClick={() => void toggleFocal(selected)}
              >
                {selected.focal ? t.slotFocalOnLabel : t.slotFocalOffLabel}
              </button>
              <button type="button" className="modal-btn ghost" disabled={busy} onClick={() => onShow(selected.id)}>
                {t.slotOpen}
              </button>
              <button type="button" className="modal-btn ghost" disabled={busy} onClick={() => onOpenWindow(selected.id)}>
                {t.openWindow}
              </button>
              <button type="button" className="modal-btn ghost" disabled={busy} onClick={() => onToggleSleep(selected.id)}>
                {selected.asleep ? t.wake : t.sleep}
              </button>
              <button
                type="button"
                className="modal-btn danger"
                disabled={busy || openIds.has(selected.id)}
                title={openIds.has(selected.id) ? t.slotDeleteBlocked : t.slotDelete}
                onClick={() => {
                  if (openIds.has(selected.id)) return
                  setSelectedId(null)
                  onRemove(selected.id)
                }}
              >
                {t.slotDelete}
              </button>
            </div>
            {openIds.has(selected.id) ? <div className="modal-hint">{t.slotDeleteBlocked}</div> : null}
          </div>
        </div>
      ) : null}
    </section>
  )
}
