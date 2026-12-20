import { useEffect, useMemo, useState } from 'react'
import type { VpsState, VpsTunnelStatus } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  /** Account whose VPS binding is being edited. */
  accountId: string
  /** VPS profile currently bound to the account (`null` = none). */
  currentVpsId: string | null
  vps: VpsState
  /** Live statuses of profiles that have a runner (`profileId -> status`). */
  statuses: Record<string, VpsTunnelStatus>
  onVps: (next: VpsState) => void
  /** Refresh the live status map (after connect/disconnect). */
  onStatuses: () => void
  /** The account record changed (binding applied). */
  onAssigned?: () => void
  /** Reports the profile picked in the dropdown (live preview, not yet applied). */
  onPick?: (profileId: string | null) => void
}

const OFF: VpsTunnelStatus = {
  state: 'off',
  profileId: null,
  host: null,
  port: null,
  error: null
}

/**
 * Per-account VPS route block inside the connection / Change IP popups.
 *
 * VPS profiles behave like proxy-pool entries: one profile can be shared by
 * several accounts (non-lock) or locked to the account that chose it (exclusive,
 * just like a pool lock). The block picks the account's profile, applies the
 * binding (+ lock), and connects/disconnects that profile's tunnel.
 */
export function VpsQuickSection({
  accountId,
  currentVpsId,
  vps,
  statuses,
  onVps,
  onStatuses,
  onAssigned,
  onPick
}: Props): JSX.Element {
  const { t } = useI18n()
  const [profileId, setProfileId] = useState(currentVpsId ?? '')
  const [lock, setLock] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)

  // Follow the account's binding when the popup opens or the account changes.
  useEffect(() => {
    setProfileId(currentVpsId ?? '')
    setNote(null)
    setError(null)
  }, [accountId, currentVpsId])

  // Tell the popup which profile is currently picked (timezone preview).
  useEffect(() => {
    onPick?.(profileId || null)
  }, [profileId, onPick])

  const chosen = useMemo(
    () => vps.profiles.find((p) => p.id === profileId) ?? null,
    [vps.profiles, profileId]
  )

  // Profiles offered to this account: nobody else locked them.
  const options = useMemo(
    () => vps.profiles.filter((p) => !p.lockAt || p.lockAt === accountId),
    [vps.profiles, accountId]
  )

  const status = chosen ? statuses[chosen.id] ?? OFF : OFF
  const online = status.state === 'online'
  const connecting = status.state === 'connecting'

  // The switch reflects the chosen profile's lock for this account.
  useEffect(() => {
    setLock(!!chosen && chosen.lockAt === accountId)
  }, [chosen, accountId])

  const currentLocked = useMemo(
    () => vps.profiles.find((p) => p.id === currentVpsId)?.lockAt === accountId,
    [vps.profiles, currentVpsId, accountId]
  )
  const unchanged =
    profileId === (currentVpsId ?? '') &&
    (profileId === '' || lock === currentLocked)

  const refreshStatuses = (): void => onStatuses()

  const connect = async (): Promise<void> => {
    if (busy || !chosen) return
    setBusy(true)
    setError(null)
    setNote(null)
    try {
      await window.muse.connectVps(chosen.id)
      onVps(await window.muse.getVps())
      refreshStatuses()
    } catch (err) {
      setError(String(err))
      refreshStatuses()
    } finally {
      setBusy(false)
    }
  }

  const disconnect = async (): Promise<void> => {
    if (busy || !chosen) return
    setBusy(true)
    setError(null)
    setNote(null)
    try {
      await window.muse.disconnectVpsProfile(chosen.id)
      refreshStatuses()
    } catch (err) {
      setError(String(err))
    } finally {
      setBusy(false)
    }
  }

  const apply = async (nextId: string): Promise<void> => {
    if (busy) return
    if (nextId) {
      const chosenProfile = vps.profiles.find((p) => p.id === nextId)
      if (!chosenProfile) return
      if (chosenProfile.lockAt && chosenProfile.lockAt !== accountId) {
        setError(t.changeVpsHeld)
        return
      }
      if (lock && chosenProfile.dipakaiOleh.some((a) => a !== accountId)) {
        setError(t.changeVpsSharedLockBlocked)
        return
      }
    }
    setBusy(true)
    setError(null)
    setNote(null)
    try {
      const res = await window.muse.assignAccountVps(accountId, nextId || null, !!nextId && lock)
      if (!res.ok) {
        setError(
          res.reason === 'held'
            ? t.changeVpsHeld
            : res.reason === 'missing-vps'
              ? t.changeVpsEmpty
              : t.changeVpsPick
        )
        return
      }
      onVps(res.vps)
      setNote(nextId ? t.changeVpsAssigned : t.changeVpsReleased)
      onAssigned?.()
    } catch (err) {
      setError(String(err))
    } finally {
      setBusy(false)
    }
  }

  const stateText = online
    ? t.vpsOnline
    : connecting
      ? t.vpsConnecting
      : status.state === 'error'
        ? t.vpsError
        : t.vpsOff

  return (
    <div className="change-vps">
      <div className="change-vps-head">
        <span className="modal-field-label change-vps-label">{t.changeVpsSelect}</span>
        <span className={`vps-state-badge s-${chosen ? status.state : 'off'}`}>{stateText}</span>
      </div>

      <select
        id="change-vps-profile"
        className="modal-input modal-select change-vps-select"
        value={profileId}
        disabled={busy || connecting}
        onChange={(e) => {
          setProfileId(e.target.value)
          setError(null)
          setNote(null)
        }}
      >
        <option value="">{t.changeVpsNone}</option>
        {options.map((p) => (
          <option key={p.id} value={p.id}>
            {`${p.name} - ${p.mode === 'ssh' ? t.vpsModeSsh : p.mode === 'socks' ? t.vpsModeSocks : t.vpsModeHttp} - ${p.host}${p.lockAt === accountId ? ` [${t.colLock}]` : ''}`}
          </option>
        ))}
      </select>

      {vps.profiles.length === 0 ? (
        <div className="modal-hint">{t.changeVpsEmpty}</div>
      ) : (
        <div className="change-vps-hint">{t.changeVpsWins}</div>
      )}

      {vps.profiles.length > 0 && options.length === 0 && vps.profiles.every((p) => p.lockAt && p.lockAt !== accountId) ? (
        <div className="modal-hint">{t.changeVpsHeld}</div>
      ) : null}

      {chosen ? (
        <>
          <div className="change-vps-usage">
            {chosen.lockAt === accountId
              ? t.changeVpsStatusLocked
              : chosen.dipakaiOleh.some((a) => a !== accountId)
                ? t.changeVpsStatusUsed
                : t.changeVpsStatusFree}
          </div>
          {online || connecting ? (
            <div className="change-vps-status">
              {online
                ? `${t.vpsOnline} - ${chosen.name}`
                : `${t.vpsConnecting} ${chosen.name}`}
            </div>
          ) : status.state === 'error' && status.error ? (
            <div className="change-vps-status err">{status.error}</div>
          ) : null}
          <div className="popup-lock-row">
            <div className="popup-lock-text">
              <span className="popup-lock-label">{t.changeVpsLock}</span>
              <span className="popup-lock-hint">{t.changeVpsLockHint}</span>
            </div>
            <button
              type="button"
              role="switch"
              aria-checked={lock}
              aria-label={t.changeVpsLock}
              className={`popup-switch ${lock ? 'on' : ''}`}
              disabled={busy}
              onClick={() => setLock((v) => !v)}
            >
              <span className="popup-switch-knob" />
            </button>
          </div>
        </>
      ) : null}

      {note ? <div className="modal-hint change-vps-note">{note}</div> : null}
      {error ? <div className="modal-hint modal-error change-vps-error">{error}</div> : null}

      <div className="change-vps-actions">
        {chosen && (online || connecting) ? (
          <button type="button" className="modal-btn ghost" disabled={busy} onClick={() => void disconnect()}>
            {t.vpsDisconnect}
          </button>
        ) : (
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy || !chosen || connecting}
            title={t.vpsConnectHint}
            onClick={() => void connect()}
          >
            {connecting ? t.vpsConnecting : t.changeVpsConnect}
          </button>
        )}
        <button
          type="button"
          className="modal-btn primary"
          disabled={busy || unchanged}
          title={
            chosen && lock && chosen.dipakaiOleh.some((a) => a !== accountId)
              ? t.changeVpsSharedLockBlocked
              : t.changeVpsAssign
          }
          onClick={() => void apply(profileId)}
        >
          {profileId ? t.changeVpsAssign : t.changeVpsRelease}
        </button>
      </div>
    </div>
  )
}
