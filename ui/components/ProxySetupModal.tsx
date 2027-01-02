import { useCallback, useEffect, useMemo, useState } from 'react'
import type { Account, ProxyEntryView, TimezoneOption, VpsState, VpsTunnelStatus } from '../types'
import { useI18n } from '../I18nContext'
import { VpsQuickSection } from './VpsQuickSection'
import { TimezoneSelect } from './TimezoneSelect'
import { countryZone } from '../timezone'
import { cleanEmail, findEmailConflict, isValidEmail, accountPosition } from '../email'

type Props = {
  /** New account the connection popup is being set up for. */
  accountId: string
  /** Existing accounts (duplicate-email check for the new account). */
  accounts: Account[]
  onClose: () => void
  /** Next without proxy/VPS: the account is kept and opens on the direct connection. */
  onDirect: () => void
  /** Connect: the account is connected through the chosen pool entry (+ lock). */
  onConfirm: (proxyId: string, lock: boolean) => void
  /** Per-account VPS route shown in the same popup (like the proxy pool). */
  vps: VpsState
  statuses: Record<string, VpsTunnelStatus>
  onVps: (next: VpsState) => void
  onStatuses: () => void
  /** VPS binding of the account changed. */
  onAssigned: () => void
  /** "World time" dropdown options. */
  tzOptions: TimezoneOption[]
  /** Zone the account would use on auto right now (route country, if known). */
  tzAuto: string | null
  /** Existing logged-out account: its current route is prefilled. */
  reconnect?: boolean
  currentProxyId?: string | null
  currentVpsId?: string | null
  currentTimezone?: string
  /** Dialog title override (default: `t.connection`). */
  title?: string
}

/**
 * Connection popup shown before a new account's login tab is created.
 *
 * Layout (top to bottom):
 * - Proxy block: on/off switch next to the "Proxy" caption, pool dropdown,
 *   country + lock; the switch off means the account goes direct.
 * - VPS block: on/off switch next to the status badge, profile dropdown + lock.
 * - World-time timezone dropdown (follows the route, or a manual pick).
 * - Bottom actions: "Next without proxy/VPS" (direct) and "Connect" (applies
 *   the picked proxy/VPS, connects the VPS tunnel when needed, then the core
 *   confirms IP/location/timezone before Muse opens).
 */
export function ProxySetupModal({
  accountId,
  accounts,
  onClose,
  onDirect,
  onConfirm,
  vps,
  statuses,
  onVps,
  onStatuses,
  onAssigned,
  tzOptions,
  tzAuto,
  reconnect = false,
  currentProxyId = null,
  currentVpsId = null,
  currentTimezone = '',
  title
}: Props): JSX.Element {
  const { t } = useI18n()
  const [entries, setEntries] = useState<ProxyEntryView[] | null>(null)
  const [proxyOn, setProxyOn] = useState(reconnect ? !!currentProxyId : true)
  const [proxyId, setProxyId] = useState(currentProxyId ?? '')
  const [lock, setLock] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  /** Progress line while Connect runs (VPS tunnel connect). */
  const [status, setStatus] = useState<string | null>(null)
  const [tz, setTz] = useState(currentTimezone)
  const [email, setEmail] = useState(() => accounts.find((a) => a.id === accountId)?.email ?? '')
  const [emailError, setEmailError] = useState<string | null>(null)
  const [vpsOn, setVpsOn] = useState(!!currentVpsId)
  const [vpsPick, setVpsPickState] = useState(currentVpsId ?? '')
  const [vpsLock, setVpsLock] = useState(false)
  const onVpsPick = useCallback((id: string | null) => setVpsPickState(id ?? ''), [])

  useEffect(() => {
    let alive = true
    window.muse
      .listProxies()
      .then((list) => {
        if (alive) setEntries(list)
      })
      .catch(() => {
        if (alive) setEntries([])
      })
    return () => {
      alive = false
    }
  }, [])

  /**
   * Entries offered: free ones, plus the account's own held/locked entry when
   * reconnecting a logged-out account. A locked entry is bound to the account
   * it was locked for, so it never shows up for another account.
   */
  const options = useMemo(
    () =>
      (entries ?? []).filter((e) => {
        if (e.lockAt && e.lockAt !== accountId) return false
        if (e.dipakai && e.dipakai !== accountId) return false
        return true
      }),
    [entries, accountId]
  )

  const chosen = proxyOn ? (options.find((e) => e.id === proxyId) ?? null) : null

  // Auto timezone follows the route: the picked VPS profile, else the chosen
  // proxy's exit country, else the account's automatic zone / PC clock.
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

  const emailConflict = useMemo(
    () => findEmailConflict(accounts, email, accountId),
    [accounts, email, accountId]
  )

  /** Saves the typed email before the account is confirmed; blocks exact duplicates. */
  const saveEmail = async (): Promise<boolean> => {
    const next = cleanEmail(email)
    const current = cleanEmail(accounts.find((a) => a.id === accountId)?.email ?? '')
    if (next === current) return true
    if (next && !isValidEmail(next)) {
      setEmailError(t.accountEmailInvalid)
      return false
    }
    if (emailConflict?.kind === 'exact') {
      setEmailError(t.accountEmailTaken(emailConflict.account.label, accountPosition(emailConflict.position)))
      return false
    }
    try {
      await window.muse.updateAccount(accountId, { email: next })
      setEmailError(null)
      return true
    } catch (err) {
      setEmailError(String(err).replace(/^Error:\s*/, ''))
      return false
    }
  }

  const saveTimezone = async (next: string): Promise<void> => {
    setTz(next)
    try {
      await window.muse.updateAccount(accountId, { timezone: next })
    } catch {
      // The picker stays usable; the next save/connect retries from the value.
    }
  }

  // Keep the selection valid when the list loads or changes.
  useEffect(() => {
    if (!entries) return
    if (proxyId && !options.some((e) => e.id === proxyId)) {
      setProxyId('')
      setLock(false)
    }
  }, [entries, options, proxyId])

  // Reconnecting a logged-out account: reflect the lock it already holds.
  useEffect(() => {
    if (!entries || !currentProxyId) return
    const entry = entries.find((e) => e.id === currentProxyId)
    if (entry) setLock(entry.lockAt === accountId)
  }, [entries, currentProxyId, accountId])

  useEffect(() => {
    if (!currentVpsId) return
    const prof = vps.profiles.find((p) => p.id === currentVpsId)
    if (prof) setVpsLock(prof.lockAt === accountId)
  }, [currentVpsId, vps.profiles, accountId])

  const onPick = (id: string): void => {
    setProxyId(id)
    // Only free entries are offered, so the switch always starts off; locking
    // is the user's choice.
    setLock(false)
  }

  const notice =
    entries && entries.length === 0
      ? t.popupPoolEmpty
      : entries && options.length === 0
        ? entries.some((e) => e.lockAt)
          ? t.lockLimit
          : t.popupHeld
        : null

  /**
   * Applies the VPS route picked in the block (binding + lock, release when the
   * switch is off, connect its tunnel when it is not online yet). Returns an
   * error message when the binding/connect is refused.
   */
  const applyVpsRoute = async (): Promise<string | null> => {
    if (vpsOn && vpsPick) {
      const prof = vps.profiles.find((p) => p.id === vpsPick)
      if (!prof) return t.changeVpsPick
      if (prof.lockAt && prof.lockAt !== accountId) return t.changeVpsHeld
      if (vpsLock && prof.dipakaiOleh.some((a) => a !== accountId)) return t.changeVpsSharedLockBlocked
      // Same profile + lock as the account already has (logged-out reconnect):
      // skip the re-assign so its views are not torn down for nothing.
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
      const st = statuses[prof.id]?.state ?? 'off'
      if (st !== 'online') {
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

  const nextWithout = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    if (!(await saveEmail())) {
      setBusy(false)
      return
    }
    // Logged-out reconnect: "Next without proxy/VPS" must also drop any old
    // VPS binding, otherwise the account keeps routing through the old VPS.
    if (currentVpsId) {
      try {
        const res = await window.muse.assignAccountVps(accountId, null, false)
        if (res.ok) {
          onVps(res.vps)
          onAssigned()
        }
      } catch (err) {
        setError(String(err))
        setBusy(false)
        return
      }
    }
    onDirect()
  }

  const connect = async (): Promise<void> => {
    if (busy) return
    if (!(await saveEmail())) return
    // Connect with a proxy turned on needs a picked entry; with the switch off it
    // goes direct. A VPS route turned on needs a picked profile.
    if (proxyOn && !chosen) {
      setError(t.popupPickHint)
      return
    }
    if (vpsOn && !vpsPick) {
      setError(t.changeVpsPick)
      return
    }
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
      if (chosen) onConfirm(chosen.id, lock)
      else onDirect()
    } catch (err) {
      setError(String(err))
      setBusy(false)
      setStatus(null)
    }
  }

  return (
    <div className="modal-overlay content-overlay">
      <div className="modal">
        <div className="modal-head">
          <div className="modal-title">{title ?? t.connection}</div>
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

        <label className="modal-field-label" htmlFor="popup-email">
          {t.accountEmail}
        </label>
        <input
          id="popup-email"
          className="modal-input"
          type="email"
          value={email}
          maxLength={254}
          placeholder={t.accountEmailPlaceholder}
          autoComplete="off"
          spellCheck={false}
          disabled={busy}
          onChange={(e) => {
            setEmail(e.target.value)
            setEmailError(null)
          }}
        />
        {emailError ? (
          <div className="modal-hint modal-error">{emailError}</div>
        ) : emailConflict?.kind === 'alias' ? (
          <div className="modal-hint account-email-warn">
            {t.accountEmailAlias(emailConflict.account.label, accountPosition(emailConflict.position))}
          </div>
        ) : (
          <div className="modal-hint">{t.accountEmailHint}</div>
        )}

        <div className="modal-field-row">
          <label className="modal-field-label" htmlFor="popup-proxy">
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
              if (proxyOn) {
                setProxyId('')
                setLock(false)
              }
            }}
          >
            <span className="popup-switch-knob" />
          </button>
        </div>
        <select
          id="popup-proxy"
          className="modal-input modal-select"
          value={proxyOn ? proxyId : ''}
          disabled={!proxyOn || busy}
          onChange={(e) => onPick(e.target.value)}
        >
          <option value="">{t.popupDirect}</option>
          {options.map((e) => (
            <option key={e.id} value={e.id}>
              {`${e.host}:${e.port} · ${e.skema} · ${e.negara || '?'}${e.lockAt ? ' · 🔒' : ''}`}
            </option>
          ))}
        </select>
        {!proxyOn ? <div className="modal-hint">{t.popupProxyOffHint}</div> : null}
        {proxyOn && notice ? <div className="modal-hint">{notice}</div> : null}
        {proxyOn && !notice && !chosen && options.length > 0 ? (
          <div className="modal-hint">{t.popupPickHint}</div>
        ) : null}

        {chosen ? (
          <>
            <label className="modal-field-label">{t.popupCountry}</label>
            <input
              type="text"
              className="modal-input modal-input-locked"
              value={chosen.negara || '—'}
              readOnly
              disabled
              aria-readonly="true"
            />
            <div className="modal-hint">
              {chosen.probeTerakhir?.ipKeluar ? `IP ${chosen.probeTerakhir.ipKeluar}` : t.neverProbed}
            </div>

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
                disabled={busy}
                onClick={() => setLock((v) => !v)}
              >
                <span className="popup-switch-knob" />
              </button>
            </div>
          </>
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
            if (!next) {
              setVpsPickState('')
              setVpsLock(false)
            }
          }}
          profileId={vpsPick}
          onProfileId={(next) => {
            onVpsPick(next || null)
            setError(null)
            const p = vps.profiles.find((pr) => pr.id === next)
            setVpsLock(!!p && p.lockAt === accountId)
          }}
          lock={vpsLock}
          onLock={setVpsLock}
          error={null}
          busy={busy}
        />

        <TimezoneSelect
          id="popup-timezone"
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
            onClick={() => void nextWithout()}
          >
            {t.nextWithoutProxyVps}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={busy}
            onClick={() => void connect()}
          >
            {busy ? t.connectBusy : t.connect}
          </button>
        </div>
      </div>
    </div>
  )
}
