import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

// Fork addition: proxy quota meter. Shows bytes counted locally at each
// account relay (today + cycle), remaining quota and 80/95% warnings when a
// cycle quota is set. Numbers are local counts, not the provider's billing.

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

export function QuotaMeterPanel() {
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

  const applyQuota = (label: string) => {
    const gb = parseFloat(quotaGb.replace(',', '.'))
    if (!Number.isFinite(gb) || gb < 0) return
    invoke<MeterEntry[]>('quota_meter_set', {
      label,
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

  return (
    <div className="quota-meter">
      <h3>Meter kuota proxy</h3>
      {entries.length === 0 && <p>Belum ada trafik proxy tercatat.</p>}
      {entries.map((e) => {
        const today = e.todayUp + e.todayDown
        const cycle = e.cycleUp + e.cycleDown
        const pct = e.quotaBytes > 0 ? Math.min(100, (cycle / e.quotaBytes) * 100) : null
        return (
          <div key={e.label} className="quota-meter-row">
            <div>
              <strong>{e.label}</strong> — hari ini {fmt(today)}, siklus ini {fmt(cycle)}
              {pct !== null && (
                <>
                  {' '}
                  dari {fmt(e.quotaBytes)} ({pct.toFixed(0)}%), sisa{' '}
                  {fmt(Math.max(0, e.quotaBytes - cycle))}
                  {e.resetDay && <> · reset {e.resetDay}</>}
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
                aria-label="Kuota siklus (GB)"
              />
              <span>GB</span>
              <input
                type="date"
                value={resetDay}
                onChange={(ev) => setResetDay(ev.target.value)}
                aria-label="Tanggal reset"
              />
              <button onClick={() => applyQuota(e.label)}>Simpan kuota</button>
              <button onClick={() => resetCycle(e.label)}>Reset siklus</button>
            </div>
          </div>
        )
      })}
    </div>
  )
}
