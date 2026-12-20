import { useCallback, useEffect, useMemo, useState } from 'react'
import type { Account, ProxyEntryView, TimezoneOption, VpsState, VpsTunnelStatus } from '../types'
import type { ChangeProxyResult } from '../types'
import { useI18n } from '../I18nContext'
import { VpsQuickSection } from './VpsQuickSection'
import { TimezoneSelect } from './TimezoneSelect'
import { countryZone } from '../timezone'

type Props = {
  /** Account whose connection is being changed. */
  accountId: string
  /** Entry the account uses now (null = direct connection). */
  currentProxyId: string | null
  /** VPS profile the account is bound to now (null = none). */
  currentVpsId: string | null
  /** Explicit timezone stored on the account (`''` = auto, follow the route). */
  currentTimezone: string
  /** Per-account VPS route shown in the same popup (like the proxy pool). */
  vps: VpsState
  statuses: Record<string, VpsTunnelStatus>
  onVps: (next: VpsState) => void
  onStatuses: () => void
  onClose: () => void
  onDone: (res: ChangeProxyResult) => void
  /** The account's VPS binding changed. */
  onAssigned: () => void
  /** "World time" dropdown options. */
  tzOptions: TimezoneOption[]
  /** Zone the account uses on auto right now (route country, if known). */
  tzAuto: string | null
  /** Account record changed outside the proxy switch (timezone picked). */
  onAccountUpdated: (account: Account) => void
}

/**
 * "Change IP" popup for an account that is already set up (header chip).
 *
 * Same idea as the add-account popup, but it edits a live account:
 * - the pool is listed, the current entry is marked and pre-selected;
 * - free entries + the account's own lock are offered (other accounts' locks
 *   never show up);
 * - `Lock IP` and `Direct connection` are always available.
 * Saving runs one transaction in the main process (hold + lock + proxyId +
 * session switch), and a proxy that can not be applied rolls the account back
 * to the one it had.
 */
export function ChangeProxyModal({
  accountId,
  currentProxyId,
  currentVpsId,
  currentTimezone,
  vps,
  statuses,
  onVps,
  onStatuses,
  onClose,
  onDone,
  onAssigned,
  tzOptions,
  tzAuto,
  onAccountUpdated
}: Props): JSX.Element {
  const { t } = useI18n()
  const [entries, setEntries] = useState<ProxyEntryView[] | null>(null)
  const [proxyId, setProxyId] = useState<string>(currentProxyId ?? '')
  const [lock, setLock] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [tz, setTz] = useState(currentTimezone)
  const [vpsPick, setVpsPick] = useState<string | null>(currentVpsId)
  const onVpsPick = useCallback((id: string | null) => setVpsPick(id), [])

  useEffect(() => {
    setTz(currentTimezone)
  }, [accountId, currentTimezone])

  const saveTimezone = async (next: string): Promise<void> => {
    setTz(next)
    setError(null)
    try {
      const updated = await window.muse.updateAccount(accountId, { timezone: next })
      if (updated) onAccountUpdated(updated)
    } catch (err) {
      setError(String(err))
    }
  }

  useEffect(() => {
    let alive = true
    window.muse
      .listProxies()
      .then((list) => {
        if (!alive) return
        setEntries(list)
        // Reopened from a tab: show the entry the account is on now (it is
        // held by this account, so it would not be pre-selected otherwise).
        if (currentProxyId && list.some((e) => e.id === currentProxyId)) {
          setProxyId(currentProxyId)
        }
      })
      .catch(() => {
        if (alive) setEntries([])
      })
    return () => {
      alive = false
    }
  }, [currentProxyId])

  const options = useMemo(
    () =>
      (entries ?? []).filter(
        (e) =>
          e.id === currentProxyId ||
          (!e.lockAt && e.id !== currentProxyId && !e.dipakai)
      ),
    [entries, currentProxyId]
  )

  const current = entries?.find((e) => e.id === currentProxyId) ?? null
  const chosen = options.find((e) => e.id === proxyId) ?? null

  // The lock starts OFF because the change applies the user's fresh choice.
  useEffect(() => {
    setLock(false)
  }, [proxyId])

  // Auto timezone preview: the VPS profile / proxy about to be applied, or
  // the current route's automatic zone, plus what decides it.
  const preview = useMemo((): { zone: string | null; source: string } => {
    const prof = vpsPick ? vps.profiles.find((p) => p.id === vpsPick) ?? null : null
    if (prof) {
      const zone = countryZone(tzOptions, prof.negara)
      if (zone) {
        return {
          zone,
          source: `${t.tzSourceVps}: ${prof.name}${prof.negara ? ` (${prof.negara})` : ''}`
        }
      }
      return { zone: tzAuto, source: `${t.tzSourceVps}: ${prof.name} — ${t.tzSourceNoCountry}` }
    }
    if (!currentVpsId) {
      // Releasing the VPS: pool proxy (or direct) decides the automatic zone.
      if (chosen) {
        const code = chosen.negaraLokasi || chosen.negara
        return {
          zone: countryZone(tzOptions, code) ?? tzAuto,
          source: `${t.tzSourceProxy}: ${chosen.host}:${chosen.port}${code ? ` (${code})` : ''}`
        }
      }
      return { zone: tzAuto, source: tzAuto ? t.tzSourceCurrent : t.tzSourcePc }
    }
    return { zone: tzAuto, source: tzAuto ? t.tzSourceCurrent : t.tzSourcePc }
  }, [chosen, tzOptions, tzAuto, vpsPick, vps.profiles, currentVpsId, t])

  const run = async (nextId: string | null, nextLock: boolean): Promise<void> => {
    if (busy) return
    setBusy(true)
    setError(null)
    try {
      const res = await window.muse.changeAccountProxy(accountId, nextId, nextLock)
      if (!res.ok) {
        setError(res.reason === 'held' ? t.popupHeld : res.reason === 'unreachable' ? t.changeIpFailed : t.changeIpMissing)
        setBusy(false)
        return
      }
      onDone(res)
    } catch {
      setError(t.changeIpFailed)
      setBusy(false)
    }
  }

  return (
    <div className="modal-overlay content-overlay">
      <div className="modal">
        <div className="modal-head">
          <div className="modal-title">{t.changeIp}</div>
          <button
            type="button"
            className="modal-close"
            title={t.cancel}
            aria-label={t.cancel}
            disabled={busy}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <div className="modal-hint">
          {t.changeIpNow}: {current ? `${current.host}:${current.port} · ${current.skema} · ${current.negara || '?'}` : t.popupDirect}
        </div>

        <label className="modal-field-label" htmlFor="change-proxy">
          {t.popupProxy}
        </label>
        <select
          id="change-proxy"
          className="modal-input modal-select"
          value={proxyId}
          onChange={(e) => setProxyId(e.target.value)}
        >
          <option value="">{t.popupDirect}</option>
          {options.map((e) => (
            <option key={e.id} value={e.id}>
              {`${e.host}:${e.port} · ${e.skema} · ${e.negara || '?'}${e.id === currentProxyId ? ' · ●' : ''}${e.lockAt ? ' · 🔒' : ''}`}
            </option>
          ))}
        </select>
        {entries && entries.length === 0 ? <div className="modal-hint">{t.popupPoolEmpty}</div> : null}

        {chosen ? (
          <div className="popup-lock-row">
            <div className="popup-lock-text">
              <span className="popup-lock-label">{t.popupLock}</span>
              <span className="popup-lock-hint">{t.popupLockHint}</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={lock}
              aria-label={t.popupLock}
              className={`popup-switch ${lock ? 'on' : ''}`}
              onClick={() => setLock((v) => !v)}
            >
              <span className="popup-switch-knob" />
            </button>
          </div>
        ) : null}

        {error ? <div className="modal-hint modal-error">{error}</div> : null}

        <div className="modal-actions">
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy}
            onClick={() => void run(null, false)}
          >
            {t.popupDirectBtn}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={busy || !chosen}
            onClick={() => {
              if (chosen) void run(chosen.id, lock)
            }}
          >
            {t.confirm}
          </button>
        </div>

        <VpsQuickSection
          accountId={accountId}
          currentVpsId={currentVpsId}
          vps={vps}
          statuses={statuses}
          onVps={onVps}
          onStatuses={onStatuses}
          onAssigned={onAssigned}
          onPick={onVpsPick}
        />

        <TimezoneSelect
          id="change-timezone"
          value={tz}
          autoZone={preview.zone}
          source={preview.source}
          onChange={(next) => void saveTimezone(next)}
          disabled={busy}
          options={tzOptions}
        />
      </div>
    </div>
  )
}
