import { useEffect, useRef, useState } from 'react'
import type { Account } from '../types'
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
  onOpenProxyPool: () => void
}

/**
 * Left sidebar: app menu, accounts, "+ Add account" and the proxy pool.
 *
 * Auto-update is OFF for this build, so the update badge that used to sit at
 * the bottom is gone instead of showing a dead "checking" state.
 */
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
  onOpenProxyPool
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
          />
        ))}

        {accounts.length === 0 && <div className="sidebar-empty">{t.noAccounts}</div>}
      </div>

      <button type="button" className="add-account-btn" onClick={onAdd} disabled={adding}>
        <span className="plus">+</span> {adding ? t.adding : t.addAccount}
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
    </aside>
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
