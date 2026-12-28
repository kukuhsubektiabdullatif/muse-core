import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

// Fork addition: proxy quota meter. Webshare quota is per group of 10
// proxies (1 GB total), not per proxy/account, so the deciding number is
// the total across all labels; per-account rows only show who spent it.
// Numbers are local relay counts, not the provider's billing.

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

function fmt(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

export function QuotaMeterPanel({ accounts = [] }: { accounts?: { id: string; label: string }[] }) {
  const nameOf = (label: string) => accounts.find((a) => a.id === label)?.label ?? label
  const [entries, setEntries] = useState<MeterEntry[]>([])
  const [quotaGb, setQuotaGb] = useState('1')
  const [resetDay, setResetDay] = useState('')

  const load = () => {
    invoke<MeterEntry[]>('quota_meter')
      .then(setEntries)
      .catch(() => setEntries([]))
  }

  useEffect(() => {
    load()
    const timer = setInterval(load, 15000)
    return () => clearInterval(timer)
  }, [])

  const applyQuota = () => {
    const gb = parseFloat(quotaGb.replace(',', '.'))
    if (!Number.isFinite(gb) || gb < 0) return
    invoke<MeterEntry[]>('quota_meter_set', {
      label: '__total__',
      quotaBytes: Math.round(gb * 1024 * 1024 * 1024),
      resetDay,
    })
      .then(setEntries)
      .catch(() => {})
  }

  const resetCycle = (label: string) => {
    invoke<MeterEntry[]>('quota_meter_reset', { label })
      .then(setEntries)
      .catch(() => {})
  }

  const rows = entries.filter((e) => e.label !== '__total__')
  const total = rows.reduce((sum, e) => sum + e.cycleUp + e.cycleDown, 0)
  const totalToday = rows.reduce((sum, e) => sum + e.todayUp + e.todayDown, 0)
  const quotaEntry = entries.find((e) => e.label === '__total__')
  const quota = quotaEntry?.quotaBytes ?? 0
  const pct = quota > 0 ? Math.min(100, (total / quota) * 100) : null

  return (
    <div className="quota-meter">
      <h3>Meter kuota proxy</h3>
      <div className="quota-meter-row">
        <div>
          <strong>Total kelompok proxy</strong> — hari ini {fmt(totalToday)}, siklus ini{' '}
          {fmt(total)}
          {pct !== null && (
            <>
              {' '}
              dari {fmt(quota)} ({pct.toFixed(0)}%), sisa {fmt(Math.max(0, quota - total))}
              {quotaEntry?.resetDay && <> · reset {quotaEntry.resetDay}</>}
              {pct >= 95 && <strong> — kuota hampir habis!</strong>}
              {pct >= 80 && pct < 95 && <strong> — kuota di atas 80%</strong>}
            </>
          )}
        </div>
        {pct !== null && (
          <div className="quota-meter-bar">
            <div style={{ width: `${pct}%` }} />
          </div>
        )}
        <div className="quota-meter-actions">
          <input
            value={quotaGb}
            onChange={(ev) => setQuotaGb(ev.target.value)}
            size={4}
            aria-label="Kuota kelompok (GB)"
          />
          <span>GB / kelompok 10 proxy</span>
          <input
            type="date"
            value={resetDay}
            onChange={(ev) => setResetDay(ev.target.value)}
            aria-label="Tanggal reset"
          />
          <button onClick={applyQuota}>Simpan kuota</button>
        </div>
      </div>
      {rows.length === 0 && <p>Belum ada trafik proxy tercatat.</p>}
      {rows.map((e) => (
        <div key={e.label} className="quota-meter-row">
          <div>
            <strong>{nameOf(e.label)}</strong> — hari ini {fmt(e.todayUp + e.todayDown)}, siklus ini{' '}
            {fmt(e.cycleUp + e.cycleDown)}
            {total > 0 && <> ({(((e.cycleUp + e.cycleDown) / total) * 100).toFixed(0)}% dari total)</>}
          </div>
          <div className="quota-meter-actions">
            <button onClick={() => resetCycle(e.label)}>Reset siklus akun ini</button>
          </div>
        </div>
      ))}
    </div>
  )
}
