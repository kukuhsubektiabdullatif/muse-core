import { useEffect, useRef, useState } from 'react'
import type { UpdateStatus } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  onOpenSettings: () => void
  /** Popup Backup & restore (same hamburger menu, below Settings). */
  onOpenBackup: () => void
  /** Account screen (slot akun, fitur #3), docked like the proxy pool/VPS. */
  onOpenSlot: () => void
  /** Monitor sesi screen (fitur #4), docked like the proxy pool/VPS. */
  onOpenMonitor: () => void
  onOpenProxyPool: () => void
  onOpenVps: () => void
  /** Tab "Skill Library": katalog prompt siap tempel untuk chat Muse. */
  onOpenSkill: () => void
  /** Tunnel is online for the VPS screen's nav indicator. */
  vpsOnline: boolean
  /** Docked panel currently open, highlighted in the nav. */
  activePanel: 'slot' | 'monitor' | 'skill' | 'vps' | 'pool' | null
}

export function Sidebar({
  onOpenSettings,
  onOpenBackup,
  onOpenProxyPool,
  onOpenVps,
  onOpenSkill,
  onOpenSlot,
  onOpenMonitor,
  vpsOnline,
  activePanel
}: Props): JSX.Element {
  const { t } = useI18n()

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <SidebarMenu onOpenSettings={onOpenSettings} onOpenBackup={onOpenBackup} />
      </div>

      <nav className="sidebar-nav">
        <button
          type="button"
          className={`proxy-pool-btn slot-nav-btn ${activePanel === 'slot' ? 'active' : ''}`}
          title={t.navDashboard}
          aria-label={t.navDashboard}
          aria-current={activePanel === 'slot' ? 'page' : undefined}
          onClick={onOpenSlot}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <rect x="3.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="13.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="3.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="13.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          </svg>
          {t.navDashboard}
        </button>

        <button
          type="button"
          className={`proxy-pool-btn monitor-nav-btn ${activePanel === 'monitor' ? 'active' : ''}`}
          title={t.monitorTitle}
          aria-label={t.monitorTitle}
          aria-current={activePanel === 'monitor' ? 'page' : undefined}
          onClick={onOpenMonitor}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M3.5 12h4l2.2-6 4.2 12 2.2-6h4.4"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          {t.monitorTitle}
        </button>

        <button
          type="button"
          className={`proxy-pool-btn skill-nav-btn ${activePanel === 'skill' ? 'active' : ''}`}
          title={t.skillTitle}
          aria-label={t.skillTitle}
          aria-current={activePanel === 'skill' ? 'page' : undefined}
          onClick={onOpenSkill}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M12 6.5Q9.5 4.5 3 4.5v13q6.5 0 9 2 2.5-2 9-2v-13q-6.5 0-9 2zM12 6.5v13"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinejoin="round"
            />
          </svg>
          {t.skillTitle}
        </button>

        <button
          type="button"
          className={`proxy-pool-btn vps-nav-btn ${vpsOnline ? 'online' : ''} ${activePanel === 'vps' ? 'active' : ''}`}
          title={t.vpsTitle}
          aria-label={t.vpsTitle}
          aria-current={activePanel === 'vps' ? 'page' : undefined}
          onClick={onOpenVps}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M12 3l7 3v5c0 4.4-2.9 8.4-7 9.5C7.9 19.4 5 15.4 5 11V6l7-3z"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinejoin="round"
            />
            <path d="M9 11.5l2 2 4-4.2" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          {t.vpsTitle}
          {vpsOnline ? <span className="vps-nav-dot" title={t.vpsOnline} /> : null}
        </button>

        <button
          type="button"
          className={`proxy-pool-btn ${activePanel === 'pool' ? 'active' : ''}`}
          title={t.proxyPool}
          aria-label={t.proxyPool}
          aria-current={activePanel === 'pool' ? 'page' : undefined}
          onClick={onOpenProxyPool}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <rect x="3.5" y="4.5" width="17" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="3.5" y="13.5" width="17" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <circle cx="7.2" cy="8" r="1" fill="currentColor" />
            <circle cx="7.2" cy="17" r="1" fill="currentColor" />
          </svg>
          {t.proxyPool}
        </button>
      </nav>

      <div className="sidebar-fill" />

      <UpdateBadge />
      <SidebarVersion />
    </aside>
  )
}

/** App version label at the bottom of the sidebar (fitur #5: Versi aplikasi). */
function SidebarVersion(): JSX.Element {
  const [version, setVersion] = useState('')
  useEffect(() => {
    window.muse
      .getVersion()
      .then(setVersion)
      .catch(() => undefined)
  }, [])
  return (
    <div className="sidebar-version" title={`Musecore ${version ? `v${version}` : ''}`}>
      Musecore {version ? `v${version}` : ''}
    </div>
  )
}

/**
 * Hamburger menu at the top-left of the sidebar. Holds app-level actions
 * (Settings and Backup & restore). Closes on outside click, Escape, or item
 * selection.
 */
function SidebarMenu({
  onOpenSettings,
  onOpenBackup
}: {
  onOpenSettings: () => void
  onOpenBackup: () => void
}): JSX.Element {
  const { t } = useI18n()
  const [open, setOpen] = useState(false)
  const ref = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!open) return
    const onDown = (e: MouseEvent): void => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false)
    }
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') setOpen(false)
    }
    window.addEventListener('mousedown', onDown)
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('mousedown', onDown)
      window.removeEventListener('keydown', onKey)
    }
  }, [open])

  return (
    <div className="menu" ref={ref}>
      <button
        type="button"
        className={`menu-btn ${open ? 'open' : ''}`}
        title={t.menu}
        aria-label={t.menu}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <path
            d="M4 7h16M4 12h16M4 17h16"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
          />
        </svg>
      </button>

      {open && (
        <div className="menu-dropdown" role="menu">
          <button
            type="button"
            className="menu-item"
            role="menuitem"
            onClick={() => {
              setOpen(false)
              onOpenSettings()
            }}
          >
            {t.settings}
          </button>
          <button
            type="button"
            className="menu-item"
            role="menuitem"
            onClick={() => {
              setOpen(false)
              onOpenBackup()
            }}
          >
            {t.backupTitle}
          </button>
        </div>
      )}
    </div>
  )
}

/** Small, non-intrusive update indicator at the bottom of the sidebar. */
function UpdateBadge(): JSX.Element | null {
  const { t } = useI18n()
  const [status, setStatus] = useState<UpdateStatus>({ state: 'idle' })

  useEffect(() => {
    window.muse.getUpdateStatus().then(setStatus)
    return window.muse.onUpdateStatus(setStatus)
  }, [])

  if (status.state === 'ready') {
    return (
      <button type="button" className="update-badge ready" onClick={() => window.muse.installUpdate()}>
        {t.updateReady(status.version)}
      </button>
    )
  }
  if (status.state === 'downloading') {
    return <div className="update-badge">{t.updateDownloading(status.percent)}</div>
  }
  if (status.state === 'available') {
    return <div className="update-badge">{t.updateAvailable(status.version)}</div>
  }
  return null
}
