import type { AppPanel, ViewVpsRoute } from '../types'
import { useI18n } from '../I18nContext'
import { ProxyChip } from './ProxyChip'
import { avatarColorHex, initialOf } from '../avatar'

type Props = {
  panels: AppPanel[]
  onClosePanel: (tabId: string) => void
  /** Ask for a proxy change on the account behind this panel. */
  onChangeIp: (accountId: string) => void
  /** Account ids that are on a pool entry (not the direct connection). */
  proxied: Set<string>
  /** Per-account online VPS route (online profile bound to that account). */
  vpsRouteFor: (accountId: string) => ViewVpsRoute | null
}

function initial(label: string): string {
  return initialOf(label)
}

/**
 * Per-panel headers shown in split view (the long tab bar is hidden). Each
 * header is positioned over its panel's top edge using the geometry computed by
 * the main process, so it lines up with the WebView2 view below it.
 */
export function PanelHeaders({
  panels,
  onClosePanel,
  onChangeIp,
  proxied,
  vpsRouteFor
}: Props): JSX.Element {
  const { t } = useI18n()
  return (
    <div className="panel-headers">
      {panels.map((panel) => (
        <div
          key={panel.tabId}
          className="panel-header"
          style={{ left: panel.x, top: panel.y, width: panel.width }}
        >
          <span
            className="panel-avatar"
            style={panel.avatar ? undefined : { background: avatarColorHex(panel.avatarColor) }}
          >
            {panel.avatar ? <img src={panel.avatar} alt="" /> : <span>{initial(panel.label)}</span>}
          </span>
          <span className="panel-name">{panel.label}</span>
          {panel.loading && <span className="panel-spinner" title={t.loading} aria-label={t.loading} />}
          <span className="panel-site">{panel.site === 'meta.ai' ? 'meta' : 'muse'}</span>
          {panel.unread > 0 && <span className="panel-unread" />}
          <ProxyChip
            compact
            proxy={panel.proxy}
            hasProxy={proxied.has(panel.accountId)}
            vps={vpsRouteFor(panel.accountId)}
            onChangeIp={() => onChangeIp(panel.accountId)}
          />
          <button
            type="button"
            className="panel-close"
            title={t.closePanel}
            aria-label={t.closePanel}
            onClick={() => onClosePanel(panel.tabId)}
          >
            ✕
          </button>
        </div>
      ))}
    </div>
  )
}