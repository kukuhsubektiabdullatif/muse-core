import type { ViewProxy, ViewVpsRoute } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  proxy: ViewProxy
  /** The account's proxy id, used only to tell "direct" apart from "unknown". */
  hasProxy: boolean
  /** Online VPS route: shown instead of the pool proxy while the tunnel wins. */
  vps?: ViewVpsRoute | null
  onChangeIp: () => void
  /** Tab/panel headers are tight: keep it like the tab strip. */
  compact?: boolean
  /**
   * Render the Change IP trigger as a span (role=button) instead of a real
   * button. Tabs are <button> elements, and a <button> can not be nested in a
   * <button>. The click stops propagation so it does not select/close the tab.
   */
  asSpan?: boolean
}

/**
 * Header chip: `🔒 1.2.3.4 · US [Change IP]`.
 *
 * The IP comes from the entry's last known exit (recorded by the last probe of
 * the entry), never from a probe fired by this chip. Before a proxy has been
 * seen it shows `— · ?`, and an account on the direct connection shows `Direct`.
 */
export function ProxyChip({ proxy, hasProxy, vps, onChangeIp, compact, asSpan }: Props): JSX.Element {
  const { t } = useI18n()
  const known = hasProxy && proxy.ip
  /**
   * Status text doubles as "open the connection popup again". Inside a tab it
   * is a span[role=button] (tabs are <button>s) and the click must not reach
   * the tab; the panel header uses a real button.
   */
  const statusHandlers = {
    onClick: (e: React.MouseEvent) => {
      e.stopPropagation()
      onChangeIp()
    },
    onKeyDown: (e: React.KeyboardEvent) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault()
        e.stopPropagation()
        onChangeIp()
      }
    }
  }
  // While the VPS tunnel is online every view exits through it (it wins over
  // the account's pool proxy), so the header shows the VPS route instead.
  const status = vps ? (
    <span
      className={`proxy-chip-ip proxy-chip-vps ${vps.host || vps.name ? '' : 'unknown'}`}
      title={vps.name ? `${t.vpsActiveBanner} ${vps.name}` : t.vpsActiveBanner}
    >
      {vps.host ?? vps.name ?? 'VPS'} · VPS
    </span>
  ) : (
    <span className={`proxy-chip-ip ${known ? '' : 'unknown'}`} title={t.changeIpNow}>
      {!hasProxy ? t.chipDirect : known ? `${proxy.ip}${proxy.negara ? ` · ${proxy.negara}` : ''}` : `— · ?`}
    </span>
  )
  const statusTrigger = asSpan ? (
    <span role="button" tabIndex={0} className="proxy-chip-status" {...statusHandlers}>
      {status}
    </span>
  ) : (
    <button type="button" className="proxy-chip-status" aria-label={t.reopenPopup} {...statusHandlers}>
      {status}
    </button>
  )
  const trigger = asSpan ? (
    <span role="button" tabIndex={0} className="proxy-chip-btn" {...statusHandlers}>
      {t.changeIp}
    </span>
  ) : (
    <button type="button" className="proxy-chip-btn" onClick={onChangeIp}>
      {t.changeIp}
    </button>
  )
  return (
    <span className={`proxy-chip ${compact ? 'compact' : ''}`}>
      {proxy.lock && !vps ? (
        <span className="proxy-chip-lock" title={t.popupLockHint} aria-hidden="true">
          🔒
        </span>
      ) : null}
      {statusTrigger}
      {trigger}
    </span>
  )
}
