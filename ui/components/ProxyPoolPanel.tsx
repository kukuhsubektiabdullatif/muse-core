import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Account, ProxyEntryView, ProxyStatus } from '../types'
import type { ProxyImportResult, ProxyProbeStatus } from '../types'
import { useI18n } from '../I18nContext'
import { QuotaMeterPanel } from './QuotaMeterPanel'
import { useQuotaGroups } from '../quotaGroups'

type Props = {
  onClose: () => void
  /** Account list, used for the "used by N accounts" column. */
  accounts: Account[]
}

const STATUSES: ProxyStatus[] = ['bebas', 'dipegang', 'mati', 'tag_salah']

/**
 * Proxy pool panel, docked right of the sidebar.
 *
 * Step 1: table of entries with host / port / scheme / country / status /
 * usage / last probe, country + status filters, host search and the default
 * sort that puts never-probed entries first.
 * Step 2: bulk paste import (`host:port:skema:user:pass:negara`), strict per
 * line validation with the offending line numbers reported back.
 */
export function ProxyPoolPanel({ onClose, accounts }: Props): JSX.Element {
  const { lang, t } = useI18n()
  const [entries, setEntries] = useState<ProxyEntryView[]>([])
  const [country, setCountry] = useState('')
  const [status, setStatus] = useState<'' | ProxyStatus>('')
  const [group, setGroup] = useState('')
  const [sortMode, setSortMode] = useState<'manual' | 'probe'>('manual')
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null)
  const groups = useQuotaGroups()
  const [search, setSearch] = useState('')
  const [importOpen, setImportOpen] = useState(false)
  const [importText, setImportText] = useState('')
  const [result, setResult] = useState<ProxyImportResult | null>(null)
  /** Outcome of the JSON export/import shown under the header. */
  const [jsonNote, setJsonNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [busy, setBusy] = useState(false)
  const [probe, setProbe] = useState<ProxyProbeStatus | null>(null)
  const [probingIds, setProbingIds] = useState<string[]>([])
  /** Row whose country tag is being edited by hand (step 6). */
  const [tagEdit, setTagEdit] = useState<{ id: string; value: string } | null>(null)
  // Refs mirror the latest state so blur/Enter handlers never read a stale copy.
  const tagEditRef = useRef(tagEdit)
  tagEditRef.current = tagEdit
  const entriesRef = useRef(entries)
  entriesRef.current = entries

  const reload = useCallback(async () => {
    try {
      setEntries(await window.muse.listProxies())
    } catch {
      setEntries([])
    }
  }, [])

  useEffect(() => {
    void reload()
  }, [reload])

  // Live probe progress + per-entry updates streamed from the main process.
  useEffect(() => {
    const offProgress = window.muse.onProxyProbeProgress((status) => setProbe(status))
    const offChanged = window.muse.onProxyChanged((entry) => {
      setEntries((list) => {
        const next = list.map((e) => (e.id === entry.id ? entry : e))
        return next.some((e) => e.id === entry.id) ? next : [...next, entry]
      })
      setProbingIds((ids) => ids.filter((id) => id !== entry.id))
    })
    // Restore backup mengganti seluruh pool sekaligus.
    const offReplaced = window.muse.onPoolReplaced((list) => {
      setEntries(list)
      setProbingIds([])
    })
    window.muse.getProxyProbeStatus().then(setProbe).catch(() => undefined)
    return () => {
      offProgress()
      offChanged()
      offReplaced()
    }
  }, [])

  const probeAll = async (): Promise<void> => {
    const running = probe?.running
    if (running) {
      await window.muse.cancelProxyProbes()
      setProbingIds([])
      return
    }
    setProbingIds(entries.map((r) => r.id))
    await window.muse.probeAllProxies()
  }

  const probeOne = async (id: string): Promise<void> => {
    setProbingIds((ids) => (ids.includes(id) ? ids : [...ids, id]))
    try {
      await window.muse.probeProxy(id)
    } finally {
      setProbingIds((ids) => ids.filter((x) => x !== id))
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

  /** Explains a status without editing anything (hover on the badge). */
  const statusHint = (e: ProxyEntryView): string => {
    if (e.negaraBelumTerverifikasi) return t.countryUnverifiedHint(e.negara)
    if (e.status === 'tag_salah' && e.negara && tagSeen(e)) {
      return t.tagMismatchHint(e.negara, tagSeen(e))
    }
    if (e.status === 'mati') return t.deadHint
    if (e.gagalBerturut > 0) return t.failedHint(e.gagalBerturut)
    return statusLabel(e.status)
  }

  const groupName = useCallback(
    (e: ProxyEntryView): string =>
      e.groupId ? (groups.find((g) => g.id === e.groupId)?.name ?? e.groupId) : t.groupManual,
    [groups, t]
  )

  const rows = useMemo(() => {
    const q = search.trim().toLowerCase()
    const filtered = entries.filter((e) => {
      if (country && e.negara !== country) return false
      if (status && e.status !== status) return false
      if (group === 'manual' && e.groupId) return false
      if (group && group !== 'manual' && e.groupId !== group) return false
      if (q) {
        const holders = [e.lockAt, e.dipakai, ...e.dipakaiOleh]
          .map((id) => (id ? (accounts.find((a) => a.id === id)?.label ?? '') : ''))
          .join(' ')
        const hay = `${e.host} ${holders} ${groupName(e)}`.toLowerCase()
        if (!hay.includes(q)) return false
      }
      return true
    })
    if (sortMode === 'probe') {
      // Urutan probe: belum probe di atas, lalu probe terbaru dulu.
      return filtered.sort((a, b) => {
        if (!a.probeTerakhir && !b.probeTerakhir) return a.host.localeCompare(b.host)
        if (!a.probeTerakhir) return -1
        if (!b.probeTerakhir) return 1
        return (b.probeTerakhir.waktu || '').localeCompare(a.probeTerakhir.waktu || '')
      })
    }
    // Urutan manual persisten: baris tidak melompat sesudah probe.
    return filtered.sort(
      (a, b) => (a.sortOrder ?? 0) - (b.sortOrder ?? 0) || a.host.localeCompare(b.host) || a.port - b.port
    )
  }, [entries, country, status, group, search, sortMode, accounts, groupName])

  const filtering = !!(country || status || group || search.trim())
  const canReorder = sortMode === 'manual' && !filtering

  const moveRow = async (id: string, direction: -1 | 1): Promise<void> => {
    setEntries(await window.muse.reorderProxy(id, direction))
  }

  const removeRow = async (id: string): Promise<void> => {
    const res = await window.muse.removeProxy(id)
    setConfirmDeleteId(null)
    setEntries(res.entries)
    if (!res.ok) {
      setJsonNote({ kind: 'err', text: res.reason === 'held' ? t.removeHeld : t.removeMissing })
    }
  }

  const accountNames = useMemo(() => {
    const map = new Map(accounts.map((a) => [a.id, a.label]))
    return (ids: string[]): string => ids.map((id) => map.get(id) ?? id).join(', ')
  }, [accounts])

  const accountName = useCallback(
    (id: string | null | undefined): string => (id ? accountNames([id]) || id : ''),
    [accountNames]
  )

  /** Reverse lock (pool table): the lock belongs to the account, it follows its choice. */
  const toggleLock = async (e: ProxyEntryView): Promise<void> => {
    const list = await window.muse.updateProxy(e.id, { lock: !e.lockAt })
    setEntries(list)
  }

  /**
   * Step 6: manual tag edit. The draft lives in state (so the input is fully
   * controlled); Enter or blur saves it, Escape discards it.
   */
  const beginTagEdit = (e: ProxyEntryView): void => {
    // An auto-detected tag starts from the country the probe actually saw.
    const detected = e.negaraOtomatis ? tagSeen(e) : ''
    setTagEdit({ id: e.id, value: detected || e.negara })
  }

  /** Saving with an empty field hands the tag back to auto-detection. */
  const commitTagEdit = async (): Promise<void> => {
    const edit = tagEditRef.current
    if (!edit) return
    setTagEdit(null)
    const raw = edit.value.trim().toUpperCase()
    if (raw && !/^[A-Z]{2}$/.test(raw)) return
    const current = entriesRef.current.find((e) => e.id === edit.id)
    if (!current) return
    // Typing a tag pins it (manual); clearing it returns to auto.
    if (!raw && current.negaraOtomatis) return
    // Clearing a manual tag means "detect it again".
    if (!raw) {
      const list = await window.muse.updateProxy(edit.id, { negara: '', auto: true })
      setEntries(list)
      return
    }
    if (raw === current.negara && !current.negaraOtomatis) return
    const list = await window.muse.updateProxy(edit.id, { negara: raw, auto: false })
    setEntries(list)
  }

  const runImport = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    try {
      const res = await window.muse.importProxies(importText)
      setResult(res)
      if (res.added.length) setImportText('')
      await reload()
    } finally {
      setBusy(false)
    }
  }

  /** JSON export: the file holds plain-text passwords, the UI says so. */
  const runExportJson = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    try {
      const res = await window.muse.exportProxiesJson()
      if (res.ok) setJsonNote({ kind: 'ok', text: t.jsonExported(res.count, res.path) })
    } finally {
      setBusy(false)
    }
  }

  /** JSON import: merged, entries arrive free and unprobed. */
  const runImportJson = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    try {
      const res = await window.muse.importProxiesJson()
      if (!res.ok) {
        if (res.reason === 'invalid-json') setJsonNote({ kind: 'err', text: t.jsonBadFile })
        else if (res.reason === 'too-large') setJsonNote({ kind: 'err', text: t.importTooLarge })
      } else {
        setImportOpen(true)
        setResult(res.result)
        await reload()
      }
    } finally {
      setBusy(false)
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

  return (
    <section className="proxy-pool-panel" aria-label={t.proxyPool}>
      <header className="proxy-pool-header">
        <span className="proxy-pool-title">{t.proxyPool}</span>
        <div className="proxy-pool-head-actions">
          <button
            type="button"
            className={`pool-probe-all ${probe?.running ? 'running' : ''}`}
            onClick={() => void probeAll()}
            disabled={!probe?.running && entries.length === 0}
            title={probe?.running ? t.probeCancel : t.probeAll}
          >
            {probe?.running
              ? `${t.probeCancel} ${t.probeProgress(probe.done, probe.total)}`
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
            className="pool-import-toggle"
            disabled={busy || entries.length === 0}
            title={t.jsonExportHint}
            onClick={() => void runExportJson()}
          >
            {t.jsonExport}
          </button>
          <button
            type="button"
            className="pool-import-toggle"
            disabled={busy}
            title={t.jsonImportHint}
            onClick={() => void runImportJson()}
          >
            {t.jsonImport}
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

      {jsonNote ? (
        <div className={`pool-json-note ${jsonNote.kind}`} role="status">
          {jsonNote.text}
          <button type="button" className="pool-json-note-close" onClick={() => setJsonNote(null)}>
            ✕
          </button>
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
              'socks5://gate.example.com:8000:user:pass\nhttp://gate.example.com:8080:user:pass:US\n203.0.113.11:8080:http'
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
              onClick={runImport}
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

      <div className="pool-quota-scroll">
        <QuotaMeterPanel accounts={accounts} proxies={entries} />
      </div>
      <div className="pool-filters">
        <select value={country} onChange={(e) => setCountry(e.target.value)} aria-label={t.filterCountry}>
          <option value="">{t.all}</option>
          {countryOptions.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </select>
        <select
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
        <select value={group} onChange={(e) => setGroup(e.target.value)} aria-label={t.filterGroup}>
          <option value="">{t.all}</option>
          <option value="manual">{t.groupManual}</option>
          {groups.map((g) => (
            <option key={g.id} value={g.id}>
              {g.name}
            </option>
          ))}
        </select>
        <select
          value={sortMode}
          onChange={(e) => setSortMode(e.target.value as 'manual' | 'probe')}
          aria-label={t.sortMode}
          title={t.sortMode}
        >
          <option value="manual">{t.sortManual}</option>
          <option value="probe">{t.sortProbe}</option>
        </select>
        <input
          type="search"
          className="pool-search"
          placeholder={t.searchPool}
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
      </div>

      {probe?.running ? (
        <div className="pool-progress" role="status">
          <div className="pool-progress-track">
            <div
              className="pool-progress-bar"
              style={{ width: `${probe.total ? Math.round((probe.done / probe.total) * 100) : 0}%` }}
            />
          </div>
          <span>
            {t.probeProgress(probe.done, probe.total)} · {t.probeOk(probe.ok)} · {t.probeFail(probe.failed)}
            {probe.warning > 0 ? ` · ${t.tagMismatch(probe.warning)}` : ''}
          </span>
        </div>
      ) : null}

      <div className="pool-table-wrap">
        {rows.length === 0 ? (
          <div className="sidebar-empty">{t.poolEmpty}</div>
        ) : (
          <table className="pool-table">
            <thead>
              <tr>
                <th aria-label={t.sortMode} />
                <th>{t.colHost}</th>
                <th>{t.colGroup}</th>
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
              {rows.map((e, rowIndex) => (
                <tr key={e.id}>
                  <td className="pool-order">
                    <button
                      type="button"
                      className="pool-order-btn"
                      title={canReorder ? t.moveUp : t.reorderFilteredHint}
                      aria-label={t.moveUp}
                      disabled={!canReorder || rowIndex === 0}
                      onClick={() => void moveRow(e.id, -1)}
                    >
                      ↑
                    </button>
                    <button
                      type="button"
                      className="pool-order-btn"
                      title={canReorder ? t.moveDown : t.reorderFilteredHint}
                      aria-label={t.moveDown}
                      disabled={!canReorder || rowIndex === rows.length - 1}
                      onClick={() => void moveRow(e.id, 1)}
                    >
                      ↓
                    </button>
                  </td>
                  <td className="pool-host" title={e.host}>
                    {e.host}
                  </td>
                  <td className="pool-group">
                    {groupName(e)}
                    {e.groupStale ? <span className="pool-group-stale">{t.groupStale}</span> : null}
                  </td>
                  <td>{e.port}</td>
                  <td>{e.skema}</td>
                  <td>
                    {tagEdit?.id === e.id ? (
                      <input
                        className="pool-tag-input"
                        value={tagEdit.value}
                        maxLength={2}
                        spellCheck={false}
                        autoFocus
                        aria-label={t.colCountry}
                        onKeyDown={(ev) => {
                          if (ev.key === 'Enter') void commitTagEdit()
                          if (ev.key === 'Escape') setTagEdit(null)
                        }}
                        onChange={(ev) => setTagEdit({ id: e.id, value: ev.target.value.toUpperCase() })}
                        onBlur={() => void commitTagEdit()}
                      />
                    ) : (
                      <button
                        type="button"
                        className={`pool-tag ${e.negaraOtomatis ? 'auto' : ''}`}
                        title={e.negaraOtomatis ? t.tagAutoHint : t.editTagHint}
                        onClick={() => beginTagEdit(e)}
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
                    {e.status === 'tag_salah' && tagSeen(e) ? (
                      <span className="pool-status-detail">
                        {e.negara} ≠ {tagSeen(e)}
                      </span>
                    ) : null}
                    {e.status !== 'mati' && e.gagalBerturut > 0 ? (
                      <span className="pool-status-detail fail">{t.failedCount(e.gagalBerturut)}</span>
                    ) : null}
                  </td>
                  <td>
                    <button
                      type="button"
                      className={`pool-lock ${e.lockAt ? 'on' : ''}`}
                      title={e.lockAt ? t.lockedByHint(accountName(e.lockAt), e.lockWaktu ? fmtTime(e.lockWaktu) : '—') : t.lockHint}
                      aria-label={t.colLock}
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
                    {confirmDeleteId === e.id ? (
                      <>
                        <button
                          type="button"
                          className="pool-delete-confirm"
                          onClick={() => void removeRow(e.id)}
                        >
                          {t.removeProxyConfirm}
                        </button>
                        <button
                          type="button"
                          className="pool-probe-btn"
                          title={t.cancel}
                          aria-label={t.cancel}
                          onClick={() => setConfirmDeleteId(null)}
                        >
                          ✕
                        </button>
                      </>
                    ) : (
                      <>
                        {probingIds.includes(e.id) ? (
                          <span className="pool-row-spinner" title={t.probing} />
                        ) : (
                          <button
                            type="button"
                            className="pool-probe-btn"
                            title={t.probeOne}
                            aria-label={t.probeOne}
                            disabled={probe?.running}
                            onClick={() => void probeOne(e.id)}
                          >
                            ⟳
                          </button>
                        )}
                        <button
                          type="button"
                          className="pool-probe-btn pool-delete-btn"
                          title={t.removeProxy}
                          aria-label={t.removeProxy}
                          onClick={() => setConfirmDeleteId(e.id)}
                        >
                          🗑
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
