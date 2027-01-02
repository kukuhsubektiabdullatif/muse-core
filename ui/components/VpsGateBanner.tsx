import { useI18n } from '../I18nContext'

type Props = {
  /** Name of the selected profile (shown in the banner). */
  profileName: string
  /** Tunnel is connecting / retrying. */
  connecting: boolean
  /** Last failure message, if any. */
  error: string | null
  /** No profile selected: nothing to connect. */
  noProfile: boolean
  onConnect: () => void
  onClose?: () => void
}

/**
 * "Wajib lewat VPS": shown over the content area while the tunnel is not
 * online. No Muse view loads in this state; the button connects the selected
 * profile (Tahap 4 adds the VPS screen it also links to).
 */
export function VpsGateBanner({ profileName, connecting, error, noProfile, onConnect, onClose }: Props): JSX.Element {
  const { t } = useI18n()
  return (
    <div className="vps-gate" role="alert">
      <div className="vps-gate-card">
        <div className="vps-gate-icon" aria-hidden="true">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
            <path
              d="M12 3l7 3v5c0 4.4-2.9 8.4-7 9.5C7.9 19.4 5 15.4 5 11V6l7-3z"
              stroke="currentColor"
              strokeWidth="1.8"
              strokeLinejoin="round"
            />
            <rect x="9" y="10.5" width="6" height="4.5" rx="1" stroke="currentColor" strokeWidth="1.6" />
            <path d="M10.2 10.5V9.3a1.8 1.8 0 013.6 0v1.2" stroke="currentColor" strokeWidth="1.6" />
          </svg>
        </div>
        <div className="vps-gate-title">{t.vpsRequiredBanner(profileName || '-')}</div>
        <div className="vps-gate-hint">
          {noProfile ? t.vpsNoProfile : error ? `${t.vpsFailed} ${error}` : t.vpsConnectNow}
        </div>
        <button
          type="button"
          className="vps-gate-btn"
          disabled={connecting || noProfile}
          onClick={onConnect}
        >
          {connecting ? t.vpsConnecting : t.vpsConnectNow}
        </button>
        {onClose ? (
          <button type="button" className="vps-gate-btn ghost" onClick={onClose}>
            {t.close}
          </button>
        ) : null}
      </div>
    </div>
  )
}
