import type { ViewProxy } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  proxy: ViewProxy
  /** The account's proxy id, used only to tell "direct" apart from "unknown". */
  hasProxy: boolean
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
export function ProxyChip({ proxy, hasProxy, onChangeIp, compact, asSpan }: Props): JSX.Element {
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
  const status = (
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
      {proxy.lock ? (
        <span className="proxy-chip-lock" title={t.popupLockHint} aria-hidden="true">
          🔒
        </span>
      ) : null}
      {statusTrigger}
      {trigger}
    </span>
  )
}
