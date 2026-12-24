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
  /** VPS route switch (top-right of the block). */
  enabled: boolean
  onEnabled: (next: boolean) => void
  /** Draft profile picked for this account (`''` = none). */
  profileId: string
  onProfileId: (next: string) => void
  /** Draft lock for the picked profile. */
  lock: boolean
  onLock: (next: boolean) => void
  /** Validation / apply error shown under the block. */
  error?: string | null
  busy?: boolean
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
 * Presentational: the popup owns the draft (enabled / profile / lock) and
 * applies it + connects the tunnel when the popup's Connect button is pressed.
 * The header carries an on/off switch next to the status badge ("Inactive"
 * when off).
 */
export function VpsQuickSection({
  accountId,
  currentVpsId,
  vps,
  statuses,
  enabled,
  onEnabled,
  profileId,
  onProfileId,
  lock,
  onLock,
  error,
  busy
}: Props): JSX.Element {
  const { t } = useI18n()
  const chosen = vps.profiles.find((p) => p.id === profileId) ?? null

  // Profiles offered to this account: nobody else locked them.
  const options = vps.profiles.filter((p) => !p.lockAt || p.lockAt === accountId)

  const status = chosen && enabled ? statuses[chosen.id] ?? OFF : OFF
  const online = status.state === 'online'
  const connecting = status.state === 'connecting'

  const stateText = !enabled || !chosen
    ? t.vpsOff
    : online
      ? t.vpsOnline
      : connecting
        ? t.vpsConnecting
        : status.state === 'error'
          ? t.vpsError
          : t.vpsOff

  const stateClass = !enabled || !chosen ? 'off' : status.state

  return (
    <div className={`change-vps ${enabled ? '' : 'is-off'}`}>
      <div className="change-vps-head">
        <span className="modal-field-label change-vps-label">{t.vpsRouteLabel}</span>
        <span className="change-vps-head-right">
          <span className={`vps-state-badge s-${stateClass}`}>{stateText}</span>
          <button
            type="button"
            role="switch"
            aria-checked={enabled}
            aria-label={t.vpsRouteLabel}
            className={`popup-switch ${enabled ? 'on' : ''}`}
            disabled={busy}
            onClick={() => onEnabled(!enabled)}
          >
            <span className="popup-switch-knob" />
          </button>
        </span>
      </div>

      <select
        id="change-vps-profile"
        className="modal-input modal-select change-vps-select"
        value={enabled ? profileId : ''}
        disabled={busy || !enabled || connecting}
        onChange={(e) => {
          onProfileId(e.target.value)
        }}
      >
        <option value="">{t.changeVpsNone}</option>
        {options.map((p) => {
          const mLabel =
            p.mode === 'ssh'
              ? t.vpsModeSsh
              : p.mode === 'socks'
                ? t.vpsModeSocks
                : p.mode === 'http'
                  ? t.vpsModeHttp
                  : p.mode === 'vless'
                    ? t.vpsModeVless
                    : t.vpsModeVmess
          return (
            <option key={p.id} value={p.id}>
              {`${p.name} - ${mLabel} - ${p.host}${p.lockAt === accountId ? ` [${t.colLock}]` : ''}`}
            </option>
          )
        })}
      </select>

      {vps.profiles.length === 0 ? (
        <div className="modal-hint">{t.changeVpsEmpty}</div>
      ) : (
        <div className="change-vps-hint">{t.changeVpsWins}</div>
      )}

      {enabled && vps.profiles.length > 0 && options.length === 0 && vps.profiles.every((p) => p.lockAt && p.lockAt !== accountId) ? (
        <div className="modal-hint">{t.changeVpsHeld}</div>
      ) : null}

      {enabled && chosen ? (
        <>
          <div className="change-vps-usage">
            {chosen.lockAt === accountId
              ? t.changeVpsStatusLocked
              : chosen.dipakaiOleh.some((a) => a !== accountId)
                ? t.changeVpsStatusUsed
                : t.changeVpsStatusFree}
            {currentVpsId === chosen.id ? '' : ''}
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
              onClick={() => onLock(!lock)}
            >
              <span className="popup-switch-knob" />
            </button>
          </div>
        </>
      ) : null}

      {error ? <div className="modal-hint modal-error change-vps-error">{error}</div> : null}
    </div>
  )
}
