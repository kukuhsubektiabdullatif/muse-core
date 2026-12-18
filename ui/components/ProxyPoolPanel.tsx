import { useEffect, useMemo, useState } from 'react'
import type { Account, ProxyEntryView, ProxyStatus } from '../types'
import type { ProxyImportResult, ProxyProbeSummary } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  onClose: () => void
  /** Account list, used for the "used by N accounts" column. */
  accounts: Account[]
}

const STATUSES: ProxyStatus[] = ['bebas', 'dipegang', 'mati', 'tag_salah']

/** Empty counters for a fresh bulk probe; `pending` holds the waiting ids. */
const EMPTY_SUMMARY: ProxyProbeSummary = { pending: [], total: 0, done: 0, ok: 0, failed: 0, warning: 0 }

/** Class of the lock column; plain symbols so the row height stays small. */
function lockClass(entry: ProxyEntryView): string {
  return entry.lockAt ? 'pool-lock on' : 'pool-lock'
}

/**
 * Proxy pool panel, docked right of the sidebar.
 *
 * Table of entries (host / port / scheme / country / status / lock / holder /
 * last probe), country + status filters, host search, and the default sort that
 * puts never-probed entries first.
 *
 * Bulk paste import (`socks5://host:port:user:pass` or
 * `host:port:skema[:user[:pass]][:negara]`, one per line) validates each line
 * and reports the offending line numbers back. Probing streams one event per
 * entry; the counters are kept here.
 */
export function ProxyPoolPanel({ onClose, accounts }: Props): JSX.Element {
  const { lang, t } = useI18n()
  const [entries, setEntries] = useState<ProxyEntryView[]>([])
  const [country, setCountry] = useState('')
  const [status, setStatus] = useState<'' | ProxyStatus>('')
  const [search, setSearch] = useState('')
  /** Country tag being edited by hand, per entry. */
  const [tagDraft, setTagDraft] = useState<Record<string, string>>({})
  const [importOpen, setImportOpen] = useState(false)
  const [importText, setImportText] = useState('')
  const [result, setResult] = useState<ProxyImportResult | null>(null)
  const [busy, setBusy] = useState(false)
  /** Per-entry progress streamed while a bulk probe runs. */
  const [summary, setSummary] = useState<ProxyProbeSummary | null>(null)
  /** Ids measured right now: one row spinner, or the whole bulk run. */
  const [probingIds, setProbingIds] = useState<string[]>([])
  /** True while the bulk probe command runs (progress comes from `summary`). */
  const [probeAllRunning, setProbeAllRunning] = useState(false)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)

  useEffect(() => {
    window.muse
      .listProxies()
      .then((list) => {
        if (Array.isArray(list)) setEntries(list)
      })
      .catch(() => setEntries([]))
  }, [])

  // Live probe progress + per-entry updates streamed from the core.
  useEffect(() => {
    const offProgress = window.muse.onProxyProbeProgress((event) => {
      // The core sends `{ id, state, latencyMs, error, negara }` per entry.
      if (!event || event.state === 'running') return
      const state = event.state
      const id = event.id
      const noCountry = event.negara === null
      setSummary((prev) => {
        if (!prev) return prev
        return {
          pending: prev.pending.filter((x) => x !== id),
          total: prev.total,
          done: Math.min(prev.total, prev.done + 1),
          ok: prev.ok + (state === 'ok' ? 1 : 0),
          failed: prev.failed + (state === 'failed' ? 1 : 0),
          warning: prev.warning + (noCountry ? 1 : 0)
        }
      })
    })
    const offChanged = window.muse.onProxyChanged((entry) => {
      if (!entry) return
      setEntries((list) => {
        const next = list.map((e) => (e.id === entry.id ? entry : e))
        return next.some((e) => e.id === entry.id) ? next : [...next, entry]
      })
      setProbingIds((ids) => ids.filter((x) => x !== entry.id))
    })
    return () => {
      offProgress()
      offChanged()
    }
  }, [])

  const reload = async (): Promise<void> => {
    const list = await window.muse.listProxies()
    if (Array.isArray(list)) setEntries(list)
  }

  const probeOne = async (id: string): Promise<void> => {
    setProbingIds((ids) => (ids.includes(id) ? ids : [...ids, id]))
    try {
      await window.muse.probeProxy(id)
    } finally {
      await reload()
      setProbingIds((ids) => ids.filter((x) => x !== id))
    }
  }

  const probeAll = async (): Promise<void> => {
    const ids = entries.map((e) => e.id)
    setProbeAllRunning(true)
    // The core probes one after another and emits an event per entry.
    setSummary({ ...EMPTY_SUMMARY, pending: ids.slice(1), total: ids.length })
    try {
      await window.muse.probeAllProxies()
    } finally {
      await reload()
      setProbeAllRunning(false)
      setSummary(null)
    }
  }

  const countryOptions = useMemo(() => {
    const set = new Set(entries.map((e) => e.negara).filter(Boolean))
    return [...set].sort()
  }, [entries])

  const statusLabel = (s: ProxyStatus): string =>
    s === 'bebas'
      ? t.statusBebas
      : s === 'dipegang'
        ? t.statusDipegang
        : s === 'mati'
          ? t.statusMati
          : t.statusTagSalah

  /** Country actually seen through the proxy on the last successful answer. */
  const tagSeen = (e: ProxyEntryView): string => (e.probeTerakhir?.negaraKeluar ?? '').toUpperCase()

  const statusHint = (e: ProxyEntryView): string => {
    if (e.negaraBelumTerverifikasi) return t.countryUnverifiedHint(e.negara)
    if (e.status === 'tag_salah' && e.negara && tagSeen(e)) {
      return t.tagMismatchHint(e.negara, tagSeen(e))
    }
    if (e.status === 'mati') return t.deadHint
    if (e.gagalBerturut > 0) return t.failedHint(e.gagalBerturut)
    return statusLabel(e.status)
  }

  const rows = useMemo(() => {
    const q = search.trim().toLowerCase()
    const filtered = entries.filter((e) => {
      if (country && e.negara !== country) return false
      if (status && e.status !== status) return false
      if (q && !e.host.toLowerCase().includes(q)) return false
      return true
    })
    // Default sort: never probed on top, then most recently probed first.
    return [...filtered].sort((a, b) => {
      if (!a.probeTerakhir && !b.probeTerakhir) return a.host.localeCompare(b.host)
      if (!a.probeTerakhir) return -1
      if (!b.probeTerakhir) return 1
      return (b.probeTerakhir.waktu || '').localeCompare(a.probeTerakhir.waktu || '')
    })
  }, [entries, country, status, search])

  const accountNames = useMemo(() => {
    const map = new Map(accounts.map((a) => [a.id, a.label]))
    return (ids: string[]): string => ids.map((id) => map.get(id) ?? id).join(', ')
  }, [accounts])

  const accountName = (id: string | null | undefined): string => (id ? accountNames([id]) || id : '')

  /** Lock belongs to the account: it follows the entry the account uses. */
  const toggleLock = async (e: ProxyEntryView): Promise<void> => {
    const list = await window.muse.updateProxy(e.id, { histeresis: !e.lockAt })
    if (Array.isArray(list)) setEntries(list)
  }

  /** Manual tag edit: Enter or blur saves it, Escape discards it. Clearing = auto. */
  const commitTag = async (e: ProxyEntryView): Promise<void> => {
    const draft = tagDraft[e.id]
    if (draft === undefined) return
    setTagDraft(({ [e.id]: _drop, ...rest }) => rest)
    const raw = draft.trim().toUpperCase()
    if (raw && !/^[A-Z]{2}$/.test(raw)) return
    if (raw === e.negara && !e.negaraOtomatis) return
    if (!raw && e.negaraOtomatis) return
    const list = await window.muse.updateProxy(e.id, { negara: raw, auto: !raw })
    if (Array.isArray(list)) setEntries(list)
  }

  const runImport = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    try {
      const res = await window.muse.importProxies(importText)
      if (res) {
        setResult(res)
        if (Array.isArray(res.added) && res.added.length > 0) setImportText('')
      }
      await reload()
    } finally {
      setBusy(false)
    }
  }

  const removeEntry = async (e: ProxyEntryView): Promise<void> => {
    const res = await window.muse.removeProxy(e.id)
    if (Array.isArray(res?.entries)) setEntries(res.entries)
    if (!res?.ok) {
      setNote({ kind: 'err', text: res?.reason === 'held' ? t.removeHeld : t.removeMissing })
    }
  }

  const fmtTime = (iso: string): string => {
    const d = new Date(iso)
    if (Number.isNaN(d.getTime())) return iso
    return d.toLocaleString(lang === 'en' ? 'en-GB' : 'id-ID', {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit'
    })
  }

  const anyProbing = probeAllRunning || probingIds.length > 0

  return (
    <section className="proxy-pool-panel" aria-label={t.proxyPool}>
      <header className="proxy-pool-header">
        <span className="proxy-pool-title">{t.proxyPool}</span>
        <div className="proxy-pool-head-actions">
          <button
            type="button"
            className={`pool-probe-all ${anyProbing ? 'running' : ''}`}
            onClick={() => void probeAll()}
            disabled={anyProbing || entries.length === 0}
            title={anyProbing ? t.probing : t.probeAll}
          >
            {anyProbing && summary
              ? t.probeProgress(summary.done, summary.total)
              : anyProbing
                ? t.probing
                : t.probeAll}
          </button>
          <button
            type="button"
            className="pool-import-toggle"
            onClick={() => {
              setImportOpen((v) => !v)
              setResult(null)
            }}
          >
            {t.importBulk}
          </button>
          <button
            type="button"
            className="proxy-pool-close"
            title={t.close}
            aria-label={t.close}
            onClick={onClose}
          >
            ✕
          </button>
        </div>
      </header>

      {note ? (
        <div className={`pool-json-note ${note.kind}`} role="status">
          {note.text}
          <button type="button" className="pool-json-note-close" onClick={() => setNote(null)}>
            ✕
          </button>
        </div>
      ) : null}

      <div className="pool-filters">
        <select
          className="pool-filter"
          value={country}
          onChange={(e) => setCountry(e.target.value)}
          aria-label={t.filterCountry}
        >
          <option value="">{t.all}</option>
          {countryOptions.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </select>
        <select
          className="pool-filter"
          value={status}
          onChange={(e) => setStatus(e.target.value as '' | ProxyStatus)}
          aria-label={t.filterStatus}
        >
          <option value="">{t.all}</option>
          {STATUSES.map((s) => (
            <option key={s} value={s}>
              {statusLabel(s)}
            </option>
          ))}
        </select>
        <input
          type="search"
          className="pool-search"
          placeholder={t.searchHost}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
      </div>

      {summary ? (
        <div className="pool-progress" role="status">
          <div className="pool-progress-track">
            <div
              className="pool-progress-bar"
              style={{ width: `${summary.total ? Math.round((summary.done / summary.total) * 100) : 0}%` }}
            />
          </div>
          <span>
            {t.probeProgress(summary.done, summary.total)} · {t.probeOk(summary.ok)} ·{' '}
            {t.probeFail(summary.failed)}
            {summary.warning > 0 ? ` · ${t.tagMismatch(summary.warning)}` : ''}
          </span>
        </div>
      ) : null}

      {importOpen ? (
        <div className="pool-import">
          <label className="modal-field-label" htmlFor="pool-import-input">
            {t.importPlaceholder}
          </label>
          <textarea
            id="pool-import-input"
            className="pool-import-text"
            rows={5}
            spellCheck={false}
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
            placeholder={
              'socks5://gate.example.com:8000:user:pass\nhttp://gate.example.com:8080:user:pass:US\n203.0.113.11:8080:http\n203.0.113.12:1080:socks5:user:pass:ID'
            }
          />
          <div className="modal-actions">
            <button
              type="button"
              className="modal-btn ghost"
              onClick={() => {
                setImportOpen(false)
                setResult(null)
              }}
            >
              {t.cancel}
            </button>
            <button
              type="button"
              className="modal-btn primary"
              disabled={busy || !importText.trim()}
              onClick={() => void runImport()}
            >
              {t.importRun}
            </button>
          </div>

          {result ? (
            <div className="pool-import-report">
              <div className="ok">{t.importAdded(result.added.length)}</div>
              {result.duplicates.length > 0 ? (
                <div className="warn">
                  {t.importDuplicates(result.duplicates.length)}
                  <ul>
                    {result.duplicates.map((d) => (
                      <li key={`dup-${d.line}`}>
                        {t.lineN(d.line)}: {d.host}:{d.port}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              {result.rejected.length > 0 ? (
                <div className="err">
                  {t.importRejected(result.rejected.length)}
                  <ul>
                    {result.rejected.map((r) => (
                      <li key={`rej-${r.line}`}>
                        {t.lineN(r.line)}: {r.reason}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </div>
          ) : null}
        </div>
      ) : null}

      <div className="pool-table-wrap">
        {rows.length === 0 ? (
          <div className="sidebar-empty">{t.poolEmpty}</div>
        ) : (
          <table className="pool-table">
            <thead>
              <tr>
                <th>{t.colHost}</th>
                <th>{t.colPort}</th>
                <th>{t.colScheme}</th>
                <th>{t.colCountry}</th>
                <th>{t.colStatus}</th>
                <th>{t.colLock}</th>
                <th>{t.colHolder}</th>
                <th>{t.colProbe}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((e) => (
                <tr key={e.id}>
                  <td className="pool-host" title={e.host}>
                    {e.host}
                  </td>
                  <td>{e.port}</td>
                  <td>{e.skema}</td>
                  <td>
                    {tagDraft[e.id] !== undefined ? (
                      <input
                        className="pool-tag-input"
                        value={tagDraft[e.id]}
                        maxLength={2}
                        spellCheck={false}
                        autoFocus
                        aria-label={t.colCountry}
                        onKeyDown={(ev) => {
                          if (ev.key === 'Enter') void commitTag(e)
                          if (ev.key === 'Escape') setTagDraft(({ [e.id]: _drop, ...rest }) => rest)
                        }}
                        onChange={(ev) =>
                          setTagDraft((draft) => ({ ...draft, [e.id]: ev.target.value.toUpperCase() }))
                        }
                        onBlur={() => void commitTag(e)}
                      />
                    ) : (
                      <button
                        type="button"
                        className={`pool-tag ${e.negaraOtomatis ? 'auto' : ''}`}
                        title={e.negaraOtomatis ? t.tagAutoHint : t.editTagHint}
                        onClick={() =>
                          setTagDraft((draft) => ({
                            ...draft,
                            [e.id]: (e.negaraOtomatis ? tagSeen(e) : '') || e.negara
                          }))
                        }
                      >
                        {e.negara || '—'}
                        {e.negaraOtomatis && e.negara ? <span className="pool-tag-auto">auto</span> : null}
                      </button>
                    )}
                  </td>
                  <td>
                    <span className={`pool-status s-${e.status}`} title={statusHint(e)}>
                      {statusLabel(e.status)}
                    </span>
                  </td>
                  <td>
                    <button
                      type="button"
                      className={lockClass(e)}
                      title={e.lockAt ? t.lockedByHint(accountName(e.lockAt), e.lockWaktu ?? '') : t.lockHint}
                      aria-label={t.colLock}
                      aria-pressed={!!e.lockAt}
                      disabled={!e.dipakai && !e.lockAt}
                      onClick={() => void toggleLock(e)}
                    >
                      {e.lockAt ? '🔒' : '🔓'}
                    </button>
                  </td>
                  <td className="pool-holder" title={e.lockAt ? accountName(e.lockAt) : accountNames(e.dipakaiOleh)}>
                    {e.lockAt ? (
                      <span className="pool-holder-name">
                        {accountName(e.lockAt)}
                        <span className="dim"> · {t.colLock}</span>
                      </span>
                    ) : e.dipakai && accountName(e.dipakai) ? (
                      <span className="pool-holder-name">{accountName(e.dipakai)}</span>
                    ) : e.dipakaiOleh.length > 0 ? (
                      <span className="pool-holder-name">{accountNames(e.dipakaiOleh)}</span>
                    ) : (
                      <span className="dim">—</span>
                    )}
                  </td>
                  <td className="pool-probe">
                    {e.probeTerakhir ? (
                      <>
                        <div>
                          {e.probeTerakhir.ipKeluar ?? '—'} · {e.probeTerakhir.negaraKeluar ?? '—'}
                        </div>
                        <div className="dim">
                          {e.negaraBelumTerverifikasi ? `${t.countryUnverified} · ` : ''}
                          {e.probeTerakhir.latencyMs != null ? `${e.probeTerakhir.latencyMs} ms · ` : ''}
                          {fmtTime(e.probeTerakhir.waktu)}
                        </div>
                      </>
                    ) : (
                      <span className="dim">{t.neverProbed}</span>
                    )}
                  </td>
                  <td className="pool-row-action">
                    {probingIds.includes(e.id) ? (
                      <span className="pool-row-spinner" title={t.probing} />
                    ) : (
                      <>
                        <button
                          type="button"
                          className="pool-probe-btn"
                          title={t.probeOne}
                          aria-label={t.probeOne}
                          disabled={anyProbing}
                          onClick={() => void probeOne(e.id)}
                        >
                          ⟳
                        </button>
                        <button
                          type="button"
                          className="pool-probe-btn danger"
                          title={t.removeProxy}
                          aria-label={t.removeProxy}
                          disabled={!!e.lockAt || !!e.dipakai || e.dipakaiOleh.length > 0}
                          onClick={() => void removeEntry(e)}
                        >
                          ✕
                        </button>
                      </>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </section>
  )
}
