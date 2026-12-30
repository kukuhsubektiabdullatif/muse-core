import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useI18n } from '../I18nContext'
import { setQuotaGroups, useQuotaGroups, type QuotaGroup } from '../quotaGroups'

// Fork addition: kelompok kuota Webshare. Satu kelompok = satu akun
// Webshare = satu API key = satu jatah (mis. 1 GB/10 proxy). Angka resmi
// (terpakai/sisa/reset) dari API Webshare; rincian per akun Muse dari meter
// lokal. Akun mengikuti proxy terkunci padanya: host proxy-nya cocok dengan
// hosts kelompok mana, di situlah dia tampil.

interface MeterEntry {
  label: string
  day: string
  todayUp: number
  todayDown: number
  cycleUp: number
  cycleDown: number
  quotaBytes: number
  resetDay: string
}

interface LockCandidate {
  proxyId: string
  host: string
  port: number
  lockAt: string | null
  dipakaiOleh: string[]
}

interface LockResult {
  ok: boolean
  reason?: string
  candidates?: LockCandidate[]
  proxy?: { host: string; port: number }
}

type Props = {
  accounts?: { id: string; label: string; proxyId: string | null }[]
  proxies?: { id: string; host: string; groupId?: string | null }[]
}

function fmt(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

function fmtDate(raw: string): string {
  return raw ? raw.slice(0, 10) : ''
}

export function QuotaMeterPanel({ accounts = [], proxies = [] }: Props) {
  const { t } = useI18n()
  const [entries, setEntries] = useState<MeterEntry[]>([])
  const groups = useQuotaGroups()
  const setGroups = setQuotaGroups
  const [formOpen, setFormOpen] = useState(false)
  const [name, setName] = useState('')
  const [apiKey, setApiKey] = useState('')
  const [busy, setBusy] = useState<string | null>(null)
  const [lockAccount, setLockAccount] = useState<Record<string, string>>({})
  const [lockCandidates, setLockCandidates] = useState<Record<string, LockCandidate[]>>({})
  const [lockMsg, setLockMsg] = useState<Record<string, string>>({})
  const [rekeyKey, setRekeyKey] = useState<Record<string, string>>({})
  const [renameId, setRenameId] = useState<string | null>(null)
  const [renameName, setRenameName] = useState('')
  const [error, setError] = useState('')
  const autoRefreshed = useRef(false)

  const loadMeter = useCallback(() => {
    invoke<MeterEntry[]>('quota_meter')
      .then(setEntries)
      .catch(() => setEntries([]))
  }, [])

  const loadGroups = useCallback(async () => {
    try {
      const list = await invoke<QuotaGroup[]>('quota_groups')
      setGroups(list)
      // Refresh kelompok basi sekali saat panel dibuka (maks 1x, anti spam API).
      if (!autoRefreshed.current) {
        autoRefreshed.current = true
        const stale = list.filter((g) => g.stale)
        for (const g of stale) {
          try {
            setGroups(await invoke<QuotaGroup[]>('quota_group_refresh', { id: g.id, force: false }))
          } catch {
            // Data lama tetap tampil dengan tanda basi.
          }
        }
      }
    } catch {
      // Pertahankan data terakhir agar pill tidak ikut kosong.
    }
  }, [])

  useEffect(() => {
    loadMeter()
    void loadGroups()
    const timer = setInterval(loadMeter, 15000)
    return () => clearInterval(timer)
  }, [loadMeter, loadGroups])

  const addGroup = async () => {
    setBusy('add')
    setError('')
    try {
      setGroups(await invoke<QuotaGroup[]>('quota_group_add', { name, apiKey }))
      setName('')
      setApiKey('')
      setFormOpen(false)
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(null)
    }
  }

  const refreshGroup = async (id: string) => {
    setBusy(id)
    setError('')
    try {
      setGroups(await invoke<QuotaGroup[]>('quota_group_refresh', { id, force: true }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(null)
    }
  }

  const removeGroup = async (id: string) => {
    setBusy(id)
    try {
      setGroups(await invoke<QuotaGroup[]>('quota_group_remove', { id }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(null)
    }
  }

  const renameGroup = async (id: string) => {
    setBusy(`rename-${id}`)
    setError('')
    try {
      // Store bersama: pill kuota ikut nama baru tanpa refresh.
      setGroups(await invoke<QuotaGroup[]>('quota_group_rename', { id, name: renameName }))
      setRenameId(null)
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(null)
    }
  }

  const lockToGroup = async (groupId: string, mode: string, proxyId?: string) => {
    const accountId = lockAccount[groupId] || accounts[0]?.id
    if (!accountId) return
    setBusy(`lock-${groupId}`)
    try {
      const result = await invoke<LockResult>('quota_group_lock_account', {
        groupId,
        accountId,
        mode,
        proxyId: proxyId ?? null,
      })
      if (result.ok && result.proxy) {
        const label = accounts.find((a) => a.id === accountId)?.label ?? accountId
        setLockMsg((m) => ({
          ...m,
          [groupId]: t.quotaLockDone(label, `${result.proxy!.host}:${result.proxy!.port}`),
        }))
        setLockCandidates((c) => ({ ...c, [groupId]: [] }))
      } else if (result.reason === 'all-used' && result.candidates) {
        setLockCandidates((c) => ({ ...c, [groupId]: result.candidates! }))
        setLockMsg((m) => ({ ...m, [groupId]: t.quotaLockAllUsed }))
      } else {
        setLockMsg((m) => ({ ...m, [groupId]: t.quotaLockFailed(result.reason ?? 'error') }))
      }
    } catch (e) {
      setLockMsg((m) => ({ ...m, [groupId]: String(e) }))
    } finally {
      setBusy(null)
    }
  }

  const rekeyGroup = async (id: string) => {
    setBusy(`rekey-${id}`)
    setError('')
    try {
      setGroups(
        await invoke<QuotaGroup[]>('quota_group_rekey', { id, apiKey: rekeyKey[id] ?? '' }),
      )
      setRekeyKey((k) => ({ ...k, [id]: '' }))
    } catch (e) {
      setError(String(e))
    } finally {
      setBusy(null)
    }
  }

  const localOf = (accountId: string) => {
    const e = entries.find((x) => x.label === accountId)
    return e ? e.cycleUp + e.cycleDown : 0
  }
  const localTodayOf = (accountId: string) => {
    const e = entries.find((x) => x.label === accountId)
    return e ? e.todayUp + e.todayDown : 0
  }
  const proxyOf = (proxyId: string | null) =>
    proxyId ? proxies.find((p) => p.id === proxyId) : undefined

  const grouped = new Set<string>()
  const groupAccounts = groups.map((g) => {
    const hosts = new Set(g.hosts)
    const members = accounts.filter((a) => {
      const proxy = proxyOf(a.proxyId)
      if (!proxy) return false
      return proxy.groupId ? proxy.groupId === g.id : hosts.has(proxy.host)
    })
    members.forEach((a) => grouped.add(a.id))
    return members
  })
  const ungrouped = accounts.filter((a) => !grouped.has(a.id) && a.proxyId)
  const rows = entries.filter((e) => e.label !== '__total__')
  const localTotal = rows.reduce((sum, e) => sum + e.cycleUp + e.cycleDown, 0)
  const localToday = rows.reduce((sum, e) => sum + e.todayUp + e.todayDown, 0)

  const accountRows = (members: Props['accounts']) =>
    (members ?? []).map((a) => (
      <div key={a.id} className="quota-account-row">
        <span className="quota-account-name">{a.label}</span>
        <span className="quota-account-local">
          hari ini {fmt(localTodayOf(a.id))} · siklus {fmt(localOf(a.id))}
        </span>
      </div>
    ))

  return (
    <section className="quota-meter">
      <div className="quota-meter-head">
        <h3>Kelompok kuota Webshare</h3>
        <span className="quota-meter-local-total">
          lokal hari ini {fmt(localToday)} · siklus {fmt(localTotal)}
        </span>
      </div>
      {error && <p className="quota-note quota-note-error">{error}</p>}
      {groups.length === 0 && (
        <p className="quota-meter-empty">
          Belum ada kelompok. Satu kelompok per akun Webshare (nama + API key) supaya sisa kuota
          resmi tiap kelompok terbaca.
        </p>
      )}
      {groups.map((g, i) => {
        const readable = g.officialOk && g.quotaBytes > 0
        const usedReadable = g.officialOk
        const pct = readable ? Math.min(100, (g.usedBytes / g.quotaBytes) * 100) : null
        const localGroup = groupAccounts[i].reduce((sum, a) => sum + localOf(a.id), 0)
        const warn = pct !== null && pct >= 80
        return (
          <article key={g.id} className="quota-group-card">
            <div className="quota-group-head">
              {renameId === g.id ? (
                <span className="quota-rename-row">
                  <input
                    value={renameName}
                    autoFocus
                    onChange={(ev) => setRenameName(ev.target.value)}
                    onKeyDown={(ev) => {
                      if (ev.key === 'Enter' && renameName.trim()) void renameGroup(g.id)
                      if (ev.key === 'Escape') setRenameId(null)
                    }}
                    aria-label={t.quotaRenameLabel}
                  />
                  <button
                    className="quota-ghost-btn"
                    disabled={busy === `rename-${g.id}` || !renameName.trim()}
                    onClick={() => void renameGroup(g.id)}
                  >
                    {t.quotaRenameSave}
                  </button>
                  <button className="quota-ghost-btn" onClick={() => setRenameId(null)}>
                    {t.quotaRenameCancel}
                  </button>
                </span>
              ) : (
                <span className="quota-group-name">{g.name}</span>
              )}
              {readable ? (
                <span className={`quota-group-remaining${warn ? ' is-warn' : ''}`}>
                  sisa {fmt(Math.max(0, g.quotaBytes - g.usedBytes))}
                </span>
              ) : usedReadable ? (
                <span className="quota-group-remaining">terpakai {fmt(g.usedBytes)}</span>
              ) : (
                <span className="quota-group-remaining is-unread">resmi belum terbaca</span>
              )}
            </div>
            {pct !== null && (
              <div className="quota-meter-bar" role="img" aria-label={`Terpakai ${pct.toFixed(0)} persen`}>
                <div className={warn ? 'is-warn' : undefined} style={{ width: `${pct}%` }} />
              </div>
            )}
            <p className="quota-group-meta">
              {readable ? (
                <>
                  terpakai {fmt(g.usedBytes)} dari {fmt(g.quotaBytes)} ({pct?.toFixed(0)}%)
                  {g.projected && ' · proyeksi'}
                  {' · '}
                </>
              ) : usedReadable ? (
                <>kuota belum terbaca · </>
              ) : null}
              {g.periodEnd && <>reset {fmtDate(g.periodEnd)} · </>}
              {g.hosts.length} proxy · lokal {fmt(localGroup)}
              {g.updatedAtUnix > 0 && (
                <>
                  {' '}
                  · {t.quotaLastSynced} {new Date(g.updatedAtUnix * 1000).toLocaleString('id-ID')}
                </>
              )}
              {g.degraded && <> · {t.quotaDegraded}</>}
            </p>
            {pct !== null && pct >= 95 && (
              <p className="quota-note quota-note-warn">Kuota kelompok ini hampir habis.</p>
            )}
            {g.lastError && <p className="quota-note quota-note-warn">{g.lastError}</p>}
            {groupAccounts[i].length > 0 ? (
              <div className="quota-account-list">{accountRows(groupAccounts[i])}</div>
            ) : (
              <p className="quota-group-meta">Belum ada akun Muse di kelompok ini.</p>
            )}
            {g.needsKey && (
              <div className="quota-add-form">
                <span className="quota-note quota-note-warn">{t.quotaNeedsKey}</span>
                <input
                  value={rekeyKey[g.id] ?? ''}
                  onChange={(ev) => setRekeyKey((k) => ({ ...k, [g.id]: ev.target.value }))}
                  placeholder="API key Webshare"
                  type="password"
                  aria-label="API key Webshare"
                />
                <button
                  className="quota-add-btn is-primary"
                  disabled={busy === `rekey-${g.id}` || !(rekeyKey[g.id] ?? '').trim()}
                  onClick={() => void rekeyGroup(g.id)}
                >
                  {t.quotaRekey}
                </button>
              </div>
            )}
            {accounts.length > 0 && (
              <div className="quota-lock-row">
                <select
                  value={lockAccount[g.id] || accounts[0].id}
                  onChange={(ev) =>
                    setLockAccount((m) => ({ ...m, [g.id]: ev.target.value }))
                  }
                  aria-label={t.quotaLockPickAccount}
                >
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.label}
                    </option>
                  ))}
                </select>
                <button
                  className="quota-ghost-btn"
                  disabled={busy === `lock-${g.id}`}
                  onClick={() => void lockToGroup(g.id, 'auto')}
                >
                  {t.quotaLockAccount}
                </button>
              </div>
            )}
            {lockMsg[g.id] && <p className="quota-note">{lockMsg[g.id]}</p>}
            {(lockCandidates[g.id] ?? []).map((c) => (
              <div key={c.proxyId} className="quota-lock-row">
                <span className="quota-group-meta">
                  {c.host}:{c.port}
                </span>
                <button
                  className="quota-ghost-btn is-danger"
                  disabled={busy === `lock-${g.id}`}
                  onClick={() => void lockToGroup(g.id, 'overwrite', c.proxyId)}
                >
                  {t.quotaLockOverwrite}
                </button>
                <button
                  className="quota-ghost-btn"
                  disabled={busy === `lock-${g.id}`}
                  onClick={() => void lockToGroup(g.id, 'share', c.proxyId)}
                >
                  {t.quotaLockShare}
                </button>
              </div>
            ))}
            <div className="quota-group-tools">
              <button
                className="quota-ghost-btn"
                disabled={busy === g.id}
                onClick={() => {
                  setRenameId(g.id)
                  setRenameName(g.name)
                }}
              >
                {t.quotaRename}
              </button>
              <button
                className="quota-ghost-btn"
                disabled={busy === g.id}
                onClick={() => void refreshGroup(g.id)}
              >
                {busy === g.id ? 'Memuat…' : 'Refresh'}
              </button>
              <button
                className="quota-ghost-btn is-danger"
                disabled={busy === g.id}
                onClick={() => void removeGroup(g.id)}
              >
                Hapus
              </button>
            </div>
          </article>
        )
      })}
      {ungrouped.length > 0 && (
        <article className="quota-group-card is-muted">
          <div className="quota-group-head">
            <span className="quota-group-name">Belum berkelompok</span>
          </div>
          <div className="quota-account-list">{accountRows(ungrouped)}</div>
        </article>
      )}
      {formOpen ? (
        <div className="quota-add-form">
          <input
            value={name}
            onChange={(ev) => setName(ev.target.value)}
            placeholder="Nama kelompok (mis. Legacy)"
            aria-label="Nama kelompok"
          />
          <input
            value={apiKey}
            onChange={(ev) => setApiKey(ev.target.value)}
            placeholder="API key Webshare"
            type="password"
            aria-label="API key Webshare"
          />
          <button
            className="quota-add-btn is-primary"
            disabled={busy === 'add' || !name.trim() || !apiKey.trim()}
            onClick={() => void addGroup()}
          >
            {busy === 'add' ? 'Memuat…' : 'Simpan kelompok'}
          </button>
          <button className="quota-ghost-btn" onClick={() => setFormOpen(false)}>
            Batal
          </button>
        </div>
      ) : (
        <button className="quota-add-btn" onClick={() => setFormOpen(true)}>
          + Tambah kelompok Webshare
        </button>
      )}
    </section>
  )
}
