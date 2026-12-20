import { useEffect, useRef, useState } from 'react'
import type { Account, UpdateStatus } from '../types'
import { AccountItem } from './AccountItem'
import { useI18n } from '../I18nContext'

type Props = {
  accounts: Account[]
  activeId: string | null
  editingId: string | null
  adding: boolean
  onAdd: () => void
  onShow: (id: string) => void
  onRemove: (id: string) => void
  onStartEdit: (id: string) => void
  onCancelEdit: () => void
  onCommitEdit: (id: string, label: string) => void
  onOpenWindow: (id: string) => void
  onOpenSettings: () => void
  onToggleSleep: (id: string) => void
  /** Slot akun screen (fitur #3), docked like the proxy pool/VPS. */
  onOpenSlot: () => void
  /** Monitor sesi screen (fitur #4), docked like the proxy pool/VPS. */
  onOpenMonitor: () => void
  onOpenProxyPool: () => void
  onOpenVps: () => void
  /** Tunnel is online for the VPS screen's nav indicator. */
  vpsOnline: boolean
}

export function Sidebar({
  accounts,
  activeId,
  editingId,
  adding,
  onAdd,
  onShow,
  onRemove,
  onStartEdit,
  onCancelEdit,
  onCommitEdit,
  onOpenWindow,
  onOpenSettings,
  onToggleSleep,
  onOpenProxyPool,
  onOpenVps,
  onOpenSlot,
  onOpenMonitor,
  vpsOnline
}: Props): JSX.Element {
  const { t } = useI18n()
  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <SidebarMenu onOpenSettings={onOpenSettings} />
      </div>

      <div className="account-list">
        {accounts.map((account) => (
          <AccountItem
            key={account.id}
            account={account}
            active={account.id === activeId}
            editing={account.id === editingId}
            onShow={() => onShow(account.id)}
            onRemove={() => onRemove(account.id)}
            onStartEdit={() => onStartEdit(account.id)}
            onCancelEdit={onCancelEdit}
            onCommitEdit={(label) => onCommitEdit(account.id, label)}
            onOpenWindow={() => onOpenWindow(account.id)}
            onToggleSleep={() => onToggleSleep(account.id)}
          />
        ))}

        {accounts.length === 0 && <div className="sidebar-empty">{t.noAccounts}</div>}
      </div>

      <button type="button" className="add-account-btn" onClick={onAdd} disabled={adding}>
        <span className="plus">+</span> {adding ? t.adding : t.addAccount}
      </button>

      <button type="button" className="proxy-pool-btn slot-nav-btn" onClick={onOpenSlot}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect x="3.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          <rect x="13.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          <rect x="3.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          <rect x="13.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
        </svg>
        {t.slotTitle}
      </button>

      <button type="button" className="proxy-pool-btn monitor-nav-btn" onClick={onOpenMonitor}>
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

      <button type="button" className="proxy-pool-btn" onClick={onOpenProxyPool}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
          <rect x="3.5" y="4.5" width="17" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          <rect x="3.5" y="13.5" width="17" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          <circle cx="7.2" cy="8" r="1" fill="currentColor" />
          <circle cx="7.2" cy="17" r="1" fill="currentColor" />
        </svg>
        {t.proxyPool}
      </button>

      <button type="button" className={`proxy-pool-btn vps-nav-btn ${vpsOnline ? 'online' : ''}`} onClick={onOpenVps}>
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
 * (currently Settings). Closes on outside click, Escape, or item selection.
 */
function SidebarMenu({ onOpenSettings }: { onOpenSettings: () => void }): JSX.Element {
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
