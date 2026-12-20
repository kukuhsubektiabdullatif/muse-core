import { useEffect, useMemo, useState } from 'react'
import type { TimezoneOption } from '../types'
import { useI18n } from '../I18nContext'
import { formatClock, loadTimezoneOptions, timezoneCity, utcOffsetLabel } from '../timezone'

type Props = {
  /** Unique id for the select element (label `htmlFor`). */
  id: string
  /** Explicit choice (IANA id); empty string = auto (follow the route country). */
  value: string
  /**
   * Timezone the account uses on auto right now (from the proxy/VPS country).
   * `null` = unknown (the PC clock is used).
   */
  autoZone: string | null
  onChange: (next: string) => void
  disabled?: boolean
  /** Options already loaded by the parent (saves an IPC when given). */
  options?: TimezoneOption[]
  /** What decides the automatic zone right now (e.g. "VPS: Singapore (SG)"). */
  source?: string | null
}

/**
 * "World time" picker: pins the timezone the account's Muse views report
 * (`Intl` / `Date`), defaulting to the exit country of the proxy/VPS so the
 * site sees local time there. Shows a live clock of the effective zone.
 */
export function TimezoneSelect({ id, value, autoZone, onChange, disabled, options: given, source }: Props): JSX.Element {
  const { t } = useI18n()
  const [loaded, setLoaded] = useState<TimezoneOption[]>([])
  const [now, setNow] = useState(() => new Date())

  useEffect(() => {
    if (given) return
    let alive = true
    loadTimezoneOptions().then((list) => {
      if (alive) setLoaded(list)
    })
    return () => {
      alive = false
    }
  }, [given])

  // One-second clock for the effective zone.
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000)
    return () => window.clearInterval(timer)
  }, [])

  const base = given ?? loaded
  const effective = value || autoZone || ''
  const zoneOptions = useMemo(() => {
    // Always offer the auto-resolved zone even if the dropdown list lacked it.
    if (effective && !base.some((o) => o.id === effective)) {
      return [
        ...base,
        { id: effective, label: `${timezoneCity(effective)} (${effective})`, country: null, defaultForCountry: false }
      ]
    }
    return base
  }, [base, effective])

  return (
    <div className="tz-field">
      <div className="tz-head">
        <label className="modal-field-label" htmlFor={id}>
          {t.tzLabel}
        </label>
        <span className="tz-clock" title={t.tzHint}>
          {effective ? (
            <>
              <b>{formatClock(effective, now)}</b>
              <span className="tz-clock-zone">
                {timezoneCity(effective)} · {utcOffsetLabel(effective, now)}
              </span>
            </>
          ) : (
            <span className="tz-clock-zone">{t.tzPcClock}</span>
          )}
        </span>
      </div>
      <select
        id={id}
        className="modal-input modal-select"
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="">
          {autoZone ? `${t.tzAuto} — ${timezoneCity(autoZone)}` : t.tzAuto}
        </option>
        {zoneOptions.map((o) => (
          <option key={o.id} value={o.id}>
            {o.label}
          </option>
        ))}
      </select>
      {source && !value ? <div className="tz-source">{source}</div> : null}
      <div className="modal-hint">{t.tzHint}</div>
    </div>
  )
}
