import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Account, SlotStatus } from '../types'
import { useI18n } from '../I18nContext'
import { avatarColorHex, avatarImage, initialOf } from '../avatar'

type Props = {
  accounts: Account[]
  onAccounts: (accounts: Account[]) => void
  /** Open the account's Muse tab (closes the monitor screen). */
  onOpen: (id: string) => void
  /** Open the slot detail of this account (switches to the Akun screen). */
  onDetail: (id: string) => void
  onClose: () => void
}

type Filter = 'all' | 'focal' | 'login'

const PAGE_SIZE = 48

function manualLabel(status: SlotStatus | null, t: ReturnType<typeof useI18n>['t']): string | null {
  if (!status) return null
  return status === 'aktif'
    ? t.slotStatusAktif
    : status === 'daftar_tunggu'
      ? t.slotStatusWaitlist
      : t.slotStatusNotLoggedIn
}

/** Timestamp (ms) of the last activity, falling back to last opened. */
function activityMs(account: Account): number {
  const iso = account.lastActivityAt || account.lastOpenedAt
  if (!iso) return 0
  const ms = new Date(iso).getTime()
  return Number.isNaN(ms) ? 0 : ms
}

/**
 * Fitur #4 — Layar Monitor sesi.
 *
 * A dedicated screen for watching session health across accounts:
 *  - activity order (latest activity first; activity = opened / new reply /
 *    detected login change),
 *  - filters Semua / Dipantau / Login terdeteksi,
 *  - search (Ctrl/Cmd+F),
 *  - account rows with quick actions Buka / Pantau / Detail,
 *  - 48-per-page pagination.
 */
export function SessionMonitorPanel({ accounts, onAccounts, onOpen, onDetail, onClose }: Props): JSX.Element {
  const { t, lang } = useI18n()
  const [search, setSearch] = useState('')
  const [filter, setFilter] = useState<Filter>('all')
  const [page, setPage] = useState(1)
  const [busyId, setBusyId] = useState<string | null>(null)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [monitoredIds, setMonitoredIds] = useState<string[]>([])
  const searchRef = useRef<HTMLInputElement>(null)

  // Background monitor tabs currently running (actual monitor.rs state).
  useEffect(() => {
    const sync = (): void => {
      window.muse.monitoredAccountIds().then(setMonitoredIds).catch(() => undefined)
    }
    sync()
    const timer = window.setInterval(sync, 2500)
    return () => window.clearInterval(timer)
  }, [])

  // Ctrl/Cmd+F focuses the search box while the screen is open.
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

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase()
    const rows = accounts.filter((a) => {
      if (filter === 'focal' && !a.focal) return false
      if (filter === 'login' && !a.loggedIn) return false
      if (
        q &&
        !a.label.toLowerCase().includes(q) &&
        !a.id.toLowerCase().includes(q) &&
        !(a.email ?? '').toLowerCase().includes(q)
      )
        return false
      return true
    })
    // Activity order: most recent activity first; never-active accounts last
    // (alphabetical) so the top of the list shows what changed lately.
    return rows.sort((a, b) => {
      const diff = activityMs(b) - activityMs(a)
      if (diff !== 0) return diff
      return a.label.localeCompare(b.label)
    })
  }, [accounts, filter, search])

  const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE))
  const safePage = Math.min(page, totalPages)
  useEffect(() => {
    setPage(1)
  }, [search, filter])
  const rows = filtered.slice((safePage - 1) * PAGE_SIZE, safePage * PAGE_SIZE)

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
    async (account: Account): Promise<void> => {
      if (busyId) return
      setBusyId(account.id)
      setNote(null)
      try {
        await window.muse.updateAccount(account.id, { focal: !account.focal })
        onAccounts(await window.muse.listAccounts())
        setNote({
          kind: 'ok',
          text: !account.focal ? t.slotFocalOn(account.label) : t.slotFocalOff
        })
      } catch (err) {
        setNote({ kind: 'err', text: String(err) })
      } finally {
        setBusyId(null)
      }
    },
    [busyId, onAccounts, t]
  )

  const monitored = useMemo(() => new Set(monitoredIds), [monitoredIds])

  return (
    <section className="slot-panel monitor-panel" aria-label={t.monitorTitle}>
      <header className="slot-header">
        <span className="slot-title">{t.monitorTitle}</span>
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

      <div className="slot-toolbar">
        <div className="slot-search-wrap">
          <input
            ref={searchRef}
            type="search"
            className="pool-search slot-search"
            placeholder={t.monitorSearchPlaceholder}
            aria-label={t.monitorSearchPlaceholder}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <kbd className="slot-kbd">Ctrl+F</kbd>
        </div>
        <div className="segmented monitor-filter" role="group" aria-label={t.monitorOrderActivity}>
          <button
            type="button"
            className={filter === 'all' ? 'active' : ''}
            aria-pressed={filter === 'all'}
            onClick={() => setFilter('all')}
          >
            {t.monitorFilterAll}
          </button>
          <button
            type="button"
            className={filter === 'focal' ? 'active' : ''}
            aria-pressed={filter === 'focal'}
            onClick={() => setFilter('focal')}
          >
            {t.monitorFilterFocal}
          </button>
          <button
            type="button"
            className={filter === 'login' ? 'active' : ''}
            aria-pressed={filter === 'login'}
            onClick={() => setFilter('login')}
          >
            {t.monitorFilterLogin}
          </button>
        </div>
        <span className="monitor-order-hint" title={t.monitorActivityHint}>
          ↓ {t.monitorOrderActivity}
        </span>
      </div>

      {accounts.length === 0 ? (
        <div className="sidebar-empty slot-empty">{t.monitorEmpty}</div>
      ) : filtered.length === 0 ? (
        <div className="sidebar-empty slot-empty">{t.monitorNoMatch}</div>
      ) : (
        <div className="pool-table-wrap monitor-table-wrap">
          <table className="pool-table monitor-table">
            <thead>
              <tr>
                <th>{t.monitorColAccount}</th>
                <th>{t.monitorColStatus}</th>
                <th>{t.monitorColActivity}</th>
                <th>{t.monitorColLastOpened}</th>
                <th>{t.monitorColActions}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((account) => {
                const image = avatarImage(account)
                const manual = manualLabel(account.statusManual, t)
                const bg = monitored.has(account.id)
                return (
                  <tr key={account.id} className={account.asleep ? 'monitor-row-asleep' : ''}>
                    <td className="monitor-account-cell">
                      <span
                        className="slot-avatar sm monitor-avatar"
                        style={{ background: avatarColorHex(account.avatarColor) }}
                      >
                        {image ? <img src={image} alt={account.label} /> : <span>{initialOf(account.label)}</span>}
                      </span>
                      <span className="monitor-account-text">
                        <span className="monitor-account-name" title={account.label}>
                          {account.label}
                          {account.focal ? (
                            <span className="monitor-focal-star" title={t.slotFocalTitle}>
                              ★
                            </span>
                          ) : null}
                        </span>
                        {account.email ? <span className="monitor-account-email">{account.email}</span> : null}
                        {manual ? <span className="monitor-manual">{manual}</span> : null}
                      </span>
                    </td>
                    <td>
                      <span
                        className={`slot-status s-${account.asleep ? 'belum_login' : account.loggedIn ? 'aktif' : 'belum_login'}`}
                      >
                        {account.asleep ? t.asleepStatus : account.loggedIn ? t.statusLoggedIn : t.statusLoggedOut}
                      </span>
                      {bg ? (
                        <span className="monitor-bg-dot" title={t.slotBgMonitorHint}>
                          ●
                        </span>
                      ) : null}
                    </td>
                    <td className="monitor-time-cell">{fmtTime(account.lastActivityAt || account.lastOpenedAt)}</td>
                    <td className="monitor-time-cell">{fmtTime(account.lastOpenedAt)}</td>
                    <td className="monitor-actions-cell">
                      <button
                        type="button"
                        className="vps-row-btn monitor-open-btn"
                        title={t.slotOpen}
                        aria-label={t.slotOpen}
                        disabled={account.asleep}
                        onClick={() => onOpen(account.id)}
                      >
                        ▶
                      </button>
                      <button
                        type="button"
                        className={`vps-row-btn monitor-star-btn ${account.focal ? 'on' : ''}`}
                        title={account.focal ? t.slotFocalHintOn : t.slotFocalHintOff}
                        aria-label={t.monitorMonitor}
                        aria-pressed={account.focal}
                        disabled={busyId === account.id}
                        onClick={() => void toggleFocal(account)}
                      >
                        ★
                      </button>
                      <button
                        type="button"
                        className="modal-btn ghost monitor-detail-btn"
                        onClick={() => onDetail(account.id)}
                      >
                        {t.monitorDetail}
                      </button>
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      )}

      {filtered.length > PAGE_SIZE ? (
        <div className="slot-pagination">
          <button
            type="button"
            className="pool-import-toggle"
            title={t.prevPage}
            aria-label={t.prevPage}
            disabled={safePage <= 1}
            onClick={() => setPage(safePage - 1)}
          >
            ‹
          </button>
          <span>{t.monitorPageOf(safePage, totalPages)}</span>
          <button
            type="button"
            className="pool-import-toggle"
            title={t.nextPage}
            aria-label={t.nextPage}
            disabled={safePage >= totalPages}
            onClick={() => setPage(safePage + 1)}
          >
            ›
          </button>
          <span className="dim">{t.monitorTotal(filtered.length)}</span>
        </div>
      ) : null}
    </section>
  )
}
