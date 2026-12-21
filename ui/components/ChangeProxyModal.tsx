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
 * - Proxy block with its own on/off switch (switch off = direct connection).
 * - VPS block with its own on/off switch + status badge; binding and tunnel
 *   connect are applied when the popup's Confirm is pressed.
 * - Timezone dropdown below the VPS block, then the footer actions.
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
  const [proxyOn, setProxyOn] = useState(true)
  const [proxyId, setProxyId] = useState<string>(currentProxyId ?? '')
  const [lock, setLock] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  /** Progress line while Connect runs (VPS tunnel connect / proxy probe). */
  const [status, setStatus] = useState<string | null>(null)
  const [tz, setTz] = useState(currentTimezone)
  const [vpsOn, setVpsOn] = useState(!!currentVpsId)
  const [vpsPick, setVpsPick] = useState<string>(currentVpsId ?? '')
  const [vpsLock, setVpsLockState] = useState(false)
  const onVpsPick = useCallback((id: string | null) => setVpsPick(id ?? ''), [])

  useEffect(() => {
    setTz(currentTimezone)
  }, [accountId, currentTimezone])

  useEffect(() => {
    setProxyOn(true)
    setVpsOn(!!currentVpsId)
    setVpsPick(currentVpsId ?? '')
    setError(null)
    setStatus(null)
  }, [accountId, currentVpsId])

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
  const chosen = proxyOn ? (options.find((e) => e.id === proxyId) ?? null) : null

  // The lock starts OFF because the change applies the user's fresh choice.
  useEffect(() => {
    setLock(false)
  }, [proxyId, proxyOn])

  // Follow the bound VPS profile's current lock when it is picked.
  useEffect(() => {
    if (!vpsPick) {
      setVpsLockState(false)
      return
    }
    const picked = vps.profiles.find((p) => p.id === vpsPick)
    setVpsLockState(!!picked && picked.lockAt === accountId)
  }, [vpsPick, vps.profiles, accountId])

  // Auto timezone preview: the VPS profile / proxy about to be applied, or
  // the current route's automatic zone, plus what decides it.
  const preview = useMemo((): { zone: string | null; source: string } => {
    const prof = vpsOn ? (vps.profiles.find((p) => p.id === vpsPick) ?? null) : null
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
    if (chosen) {
      const code = chosen.negaraLokasi || chosen.negara
      return {
        zone: countryZone(tzOptions, code) ?? tzAuto,
        source: `${t.tzSourceProxy}: ${chosen.host}:${chosen.port}${code ? ` (${code})` : ''}`
      }
    }
    return { zone: tzAuto, source: tzAuto ? t.tzSourceCurrent : t.tzSourcePc }
  }, [chosen, tzOptions, tzAuto, vpsOn, vpsPick, vps.profiles, t])

  /**
   * Applies the VPS block: binds the picked profile (+ lock) and connects its
   * tunnel when it is not online yet; a switched-off VPS releases the binding.
   */
  const applyVpsRoute = async (): Promise<string | null> => {
    if (vpsOn && vpsPick) {
      const prof = vps.profiles.find((p) => p.id === vpsPick)
      if (!prof) return t.changeVpsPick
      if (prof.lockAt && prof.lockAt !== accountId) return t.changeVpsHeld
      if (vpsLock && prof.dipakaiOleh.some((a) => a !== accountId)) return t.changeVpsSharedLockBlocked
      // Same profile + same lock: nothing to re-assign (re-assigning would
      // close and reopen the account's views for no reason).
      const sameBinding = currentVpsId === prof.id && vpsLock === (prof.lockAt === accountId)
      if (!sameBinding) {
        const res = await window.muse.assignAccountVps(accountId, prof.id, vpsLock)
        if (!res.ok) {
          return res.reason === 'held'
            ? t.changeVpsHeld
            : res.reason === 'missing-vps'
              ? t.changeVpsEmpty
              : t.changeVpsPick
        }
        onVps(res.vps)
        onAssigned()
      }
      if ((statuses[prof.id]?.state ?? 'off') !== 'online') {
        // SSH tunnel connect can take several seconds: tell the user what is
        // happening instead of leaving the popup silently disabled.
        setStatus(t.changeIpConnectingVps(prof.name))
        try {
          await window.muse.connectVps(prof.id)
        } catch (err) {
          onStatuses()
          onVps(await window.muse.getVps().catch(() => vps))
          return String(err)
        }
        onStatuses()
      }
      return null
    }
    if (!vpsOn && currentVpsId) {
      const res = await window.muse.assignAccountVps(accountId, null, false)
      if (res.ok) {
        onVps(res.vps)
        onAssigned()
      }
    }
    return null
  }

  const run = async (nextId: string | null, nextLock: boolean): Promise<void> => {
    if (busy) return
    if (nextId && !options.some((e) => e.id === nextId)) return
    setBusy(true)
    setError(null)
    setStatus(null)
    try {
      const vpsError = await applyVpsRoute()
      if (vpsError) {
        setError(vpsError)
        setBusy(false)
        setStatus(null)
        return
      }
      setStatus(t.changeIpApplying)
      const res = await window.muse.changeAccountProxy(accountId, nextId, nextLock)
      if (!res.ok) {
        setError(res.reason === 'held' ? t.popupHeld : res.reason === 'unreachable' ? t.changeIpFailed : t.changeIpMissing)
        setBusy(false)
        setStatus(null)
        return
      }
      onDone(res)
    } catch {
      setError(t.changeIpFailed)
      setBusy(false)
      setStatus(null)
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

        <div className="modal-field-row">
          <label className="modal-field-label" htmlFor="change-proxy">
            {t.popupProxy}
          </label>
          <button
            type="button"
            role="switch"
            aria-checked={proxyOn}
            aria-label={t.popupProxy}
            className={`popup-switch ${proxyOn ? 'on' : ''}`}
            disabled={busy}
            onClick={() => {
              setProxyOn((v) => !v)
              setError(null)
            }}
          >
            <span className="popup-switch-knob" />
          </button>
        </div>
        <select
          id="change-proxy"
          className="modal-input modal-select"
          value={proxyOn ? proxyId : ''}
          disabled={!proxyOn || busy}
          onChange={(e) => setProxyId(e.target.value)}
        >
          <option value="">{t.popupDirect}</option>
          {options.map((e) => (
            <option key={e.id} value={e.id}>
              {`${e.host}:${e.port} · ${e.skema} · ${e.negara || '?'}${e.id === currentProxyId ? ' · ●' : ''}${e.lockAt ? ' · 🔒' : ''}`}
            </option>
          ))}
        </select>
        {!proxyOn ? <div className="modal-hint">{t.popupProxyOffHint}</div> : null}
        {proxyOn && entries && entries.length === 0 ? <div className="modal-hint">{t.popupPoolEmpty}</div> : null}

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

        <VpsQuickSection
          accountId={accountId}
          currentVpsId={currentVpsId}
          vps={vps}
          statuses={statuses}
          enabled={vpsOn}
          onEnabled={(next) => {
            setVpsOn(next)
            setError(null)
            if (next && !vpsPick && currentVpsId) setVpsPick(currentVpsId)
          }}
          profileId={vpsPick}
          onProfileId={(next) => {
            onVpsPick(next || null)
            setError(null)
          }}
          lock={vpsLock}
          onLock={setVpsLockState}
          error={null}
          busy={busy}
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

        {busy && status ? (
          <div className="route-check-loading change-ip-status" role="status">
            <span className="route-check-spinner" aria-hidden="true" />
            {status}
          </div>
        ) : null}

        {error ? <div className="modal-hint modal-error popup-error">{error}</div> : null}

        <div className="modal-actions popup-footer-actions">
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy}
            onClick={() => void run(null, false)}
          >
            {t.nextWithoutProxyVps}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={busy}
            onClick={() => {
              if (proxyOn && !chosen) {
                setError(t.popupPickHint)
                return
              }
              void run(chosen?.id ?? null, lock)
            }}
          >
            {busy ? t.connectBusy : t.connect}
          </button>
        </div>
      </div>
    </div>
  )
}
