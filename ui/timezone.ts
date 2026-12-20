import type { TimezoneOption } from './types'

/** Requests per renderer: options come from the core, cached after first load. */
let optionsPromise: Promise<TimezoneOption[]> | null = null

const FALLBACK_OPTIONS: TimezoneOption[] = [
  { id: 'Asia/Jakarta', label: 'Jakarta (Asia/Jakarta)', country: 'ID', defaultForCountry: true },
  { id: 'Asia/Singapore', label: 'Singapore (Asia/Singapore)', country: 'SG', defaultForCountry: true },
  { id: 'Asia/Tokyo', label: 'Tokyo (Asia/Tokyo)', country: 'JP', defaultForCountry: true },
  { id: 'Europe/London', label: 'London (Europe/London)', country: 'GB', defaultForCountry: true },
  { id: 'America/New_York', label: 'New York (America/New_York)', country: 'US', defaultForCountry: true }
]

/** Loads the timezone options once (falls back to a tiny list if IPC fails). */
export function loadTimezoneOptions(): Promise<TimezoneOption[]> {
  if (!optionsPromise) {
    optionsPromise = window.muse
      .getTimezones()
      .then((res) => (res.options?.length ? res.options : FALLBACK_OPTIONS))
      .catch(() => FALLBACK_OPTIONS)
  }
  return optionsPromise
}

/** City/area name for a timezone id, e.g. `Asia/Singapore` -> `Singapore`. */
export function timezoneCity(id: string): string {
  const parts = id.split('/')
  return (parts[parts.length - 1] ?? id).replace(/_/g, ' ')
}

/** Default timezone (IANA id) for an ISO country code from the option list. */
export function countryZone(options: TimezoneOption[], country: string | null | undefined): string | null {
  const code = (country ?? '').trim().toUpperCase()
  if (!code) return null
  const hit = options.find((o) => o.defaultForCountry && o.country === code)
  return hit ? hit.id : null
}

/** Current wall-clock time in a timezone (HH:MM:SS), or `--:--:--` if invalid. */
export function formatClock(id: string | null | undefined, now: Date = new Date()): string {
  if (!id) return '--:--:--'
  try {
    return new Intl.DateTimeFormat('en-GB', {
      timeZone: id,
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hour12: false
    }).format(now)
  } catch {
    return '--:--:--'
  }
}

/** Short date + time in a timezone (e.g. `20 Dec, 15:04`). */
export function formatZoneDateTime(
  id: string | null | undefined,
  now: Date = new Date(),
  locale: 'id' | 'en' = 'en'
): string {
  if (!id) return '—'
  try {
    return new Intl.DateTimeFormat(locale === 'id' ? 'id-ID' : 'en-GB', {
      timeZone: id,
      day: 'numeric',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
      hour12: false
    }).format(now)
  } catch {
    return '—'
  }
}

/** UTC offset of `id` at `now`, e.g. `UTC+7` / `UTC-3:30`. */
export function utcOffsetLabel(id: string | null | undefined, now: Date = new Date()): string {
  if (!id) return ''
  try {
    const parts = new Intl.DateTimeFormat('en-GB', {
      timeZone: id,
      hour: '2-digit',
      minute: '2-digit',
      hour12: false
    }).format(now)
    const [th, tm] = parts.split(':').map(Number)
    // Wall time at the destination minus UTC = the zone's offset.
    const utcMinutes = now.getUTCHours() * 60 + now.getUTCMinutes()
    let diff = th * 60 + tm - utcMinutes
    if (diff > 720) diff -= 1440
    if (diff < -720) diff += 1440
    const sign = diff >= 0 ? '+' : '-'
    const abs = Math.abs(diff)
    const hh = Math.floor(abs / 60)
    const mm = abs % 60
    return `UTC${sign}${hh}${mm ? `:${String(mm).padStart(2, '0')}` : ''}`
  } catch {
    return ''
  }
}
