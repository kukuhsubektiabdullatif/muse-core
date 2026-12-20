import type { AppSettings } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  settings: AppSettings
  onToggleSidebar: () => void
  /** Tunnel VPS is online (small chip). */
  vpsOnline: boolean
  /** "Wajib lewat VPS" is on (chip stays visible while offline). */
  vpsRequired: boolean
  /** Opens the VPS screen. */
  onOpenVps: () => void
  split: boolean
  canSplit: boolean
  onToggleSplit: () => void
}

export function Toolbar({
  settings,
  onToggleSidebar,
  vpsOnline,
  vpsRequired,
  onOpenVps,
  split,
  canSplit,
  onToggleSplit
}: Props): JSX.Element {
  const { t } = useI18n()
  return (
    <div className="toolbar">
      <button
        className="sidebar-toggle"
        title={settings.sidebarHidden ? t.showSidebar : t.hideSidebar}
        aria-label={t.hideSidebar}
        aria-pressed={!settings.sidebarHidden}
        onClick={onToggleSidebar}
      >
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect x="3.5" y="4.5" width="17" height="15" rx="2.2" stroke="currentColor" strokeWidth="1.6" />
          <path d="M9 4.8v14.4" stroke="currentColor" strokeWidth="1.6" />
        </svg>
      </button>
      <button
        className={`split-toggle ${split ? 'on' : ''}`}
        title={split ? t.unsplitView : t.splitView}
        aria-label={split ? t.unsplitView : t.splitView}
        aria-pressed={split}
        onClick={onToggleSplit}
        disabled={!canSplit}
      >
        <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect x="3.5" y="4.5" width="17" height="15" rx="2.2" stroke="currentColor" strokeWidth="1.6" />
          <path d="M12 4.8v14.4" stroke="currentColor" strokeWidth="1.6" />
        </svg>
      </button>
      <span className="toolbar-sep" />
      <button title={t.back} onClick={() => window.muse.goBack()}>
        ‹
      </button>
      <button title={t.forward} onClick={() => window.muse.goForward()}>
        ›
      </button>
      <button title={t.reload} onClick={() => window.muse.reload()}>
        ⟳
      </button>
      <div className="toolbar-spacer" />
      {vpsOnline || vpsRequired ? (
        <button
          type="button"
          className={`site-toggle vps-toolbar-chip ${vpsOnline ? 'on' : ''}`}
          title={vpsOnline ? t.vpsOnline : t.vpsRequired}
          onClick={onOpenVps}
        >
          <span className={`vps-toolbar-dot ${vpsOnline ? 'on' : ''}`} />
          VPS
        </button>
      ) : null}
      <button className="site-toggle" title={t.toggleSite} onClick={() => window.muse.toggleSite()}>
        muse.ai ⇄ meta.ai
      </button>
    </div>
  )
}
