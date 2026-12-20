import { useEffect, useRef, useState } from 'react'
import type { Account, UpdateStatus } from '../types'
import { useI18n } from '../I18nContext'
import { avatarColorHex, avatarImage, initialOf } from '../avatar'

type Props = {
  accounts: Account[]
  activeId: string | null
  /** Open (or focus) an account's Muse tab from the sidebar account dropdown. */
  onShow: (id: string) => void
  onOpenSettings: () => void
  /** Slot akun screen (fitur #3), docked like the proxy pool/VPS. */
  onOpenSlot: () => void
  onOpenProxyPool: () => void
  onOpenVps: () => void
  /** Tunnel is online for the VPS screen's nav indicator. */
  vpsOnline: boolean
}

export function Sidebar({
  accounts,
  activeId,
  onShow,
  onOpenSettings,
  onOpenProxyPool,
  onOpenVps,
  onOpenSlot,
  vpsOnline
}: Props): JSX.Element {
  const { t } = useI18n()
  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <SidebarMenu onOpenSettings={onOpenSettings} />
      </div>

      <nav className="sidebar-nav">
        <AccountDropdown accounts={accounts} activeId={activeId} onShow={onShow} onOpenSlot={onOpenSlot} />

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
      </nav>

      <div className="sidebar-fill" />

      <UpdateBadge />
      <SidebarVersion />
    </aside>
  )
}

/**
 * Sidebar "Accounts" row with a dropdown arrow: the label opens the Accounts
 * panel, the arrow drops down every account (small avatar + name + status) so
 * a tab can be opened from any view without leaving the Muse content.
 */
function AccountDropdown({
  accounts,
  activeId,
  onShow,
  onOpenSlot
}: {
  accounts: Account[]
  activeId: string | null
  onShow: (id: string) => void
  onOpenSlot: () => void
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

  const statusText = (account: Account): string =>
    account.asleep
      ? t.asleepStatus
      : account.loggedIn
        ? t.statusLoggedIn
        : t.statusLoggedOut

  return (
    <div className={`sidebar-acc ${open ? 'open' : ''}`} ref={ref}>
      <div className="sidebar-acc-row">
        <button
          type="button"
          className="proxy-pool-btn slot-nav-btn"
          onClick={() => {
            setOpen(false)
            onOpenSlot()
          }}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <rect x="3.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="13.5" y="3.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="3.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
            <rect x="13.5" y="13.5" width="7" height="7" rx="1.8" stroke="currentColor" strokeWidth="1.6" />
          </svg>
          {t.slotTitle}
        </button>
        <button
          type="button"
          className="sidebar-acc-toggle"
          title={t.accountDropdown}
          aria-label={t.accountDropdown}
          aria-haspopup="menu"
          aria-expanded={open}
          onClick={() => setOpen((v) => !v)}
        >
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M6 9l6 6 6-6"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>
      </div>

      {open && (
        <div className="sidebar-acc-menu" role="menu">
          {accounts.length === 0 ? (
            <div className="sidebar-acc-empty">{t.noAccounts}</div>
          ) : (
            accounts.map((account) => {
              const image = avatarImage(account)
              return (
                <button
                  key={account.id}
                  type="button"
                  role="menuitem"
                  className={`sidebar-acc-item ${account.id === activeId ? 'active' : ''} ${account.asleep ? 'asleep' : ''}`}
                  title={`${account.label} — ${statusText(account)}`}
                  onClick={() => {
                    setOpen(false)
                    onShow(account.id)
                  }}
                >
                  <span
                    className="sidebar-acc-avatar"
                    style={{ background: avatarColorHex(account.avatarColor) }}
                  >
                    {image ? <img src={image} alt="" /> : <span>{initialOf(account.label)}</span>}
                    {account.unread > 0 ? (
                      <span className="sidebar-acc-unread">{account.unread > 99 ? '99+' : account.unread}</span>
                    ) : null}
                  </span>
                  <span className="sidebar-acc-name">{account.label}</span>
                  <span
                    className={`sidebar-acc-dot ${account.asleep ? 'sleep' : account.loggedIn ? 'on' : 'off'}`}
                    title={statusText(account)}
                  />
                </button>
              )
            })
          )}
        </div>
      )}
    </div>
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
