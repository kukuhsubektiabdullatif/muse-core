import { useEffect, useRef, useState } from 'react'
import type { Account } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  account: Account
  active: boolean
  editing: boolean
  onShow: () => void
  onRemove: () => void
  onStartEdit: () => void
  onCancelEdit: () => void
  onCommitEdit: (label: string) => void
  onOpenWindow: () => void
}

function initial(label: string): string {
  const trimmed = label.trim()
  return trimmed ? trimmed.charAt(0).toUpperCase() : '?'
}

/**
 * One row in the sidebar: avatar, name (double-click to rename), login status
 * and the row actions. Sleep and the per-view proxy chip come with the tab
 * port, so they are not drawn here yet.
 */
export function AccountItem({
  account,
  active,
  editing,
  onShow,
  onRemove,
  onStartEdit,
  onCancelEdit,
  onCommitEdit,
  onOpenWindow
}: Props): JSX.Element {
  const { t } = useI18n()
  const [draft, setDraft] = useState(account.label)
  const inputRef = useRef<HTMLInputElement>(null)
  const committedRef = useRef(false)

  useEffect(() => {
    if (editing) {
      committedRef.current = false
      setDraft(account.label)
      requestAnimationFrame(() => {
        inputRef.current?.focus()
        inputRef.current?.select()
      })
    }
  }, [editing, account.label])

  const commit = (): void => {
    if (committedRef.current) return
    committedRef.current = true
    const value = draft.trim()
    if (!value) {
      onCancelEdit()
      return
    }
    onCommitEdit(value)
  }

  const cancel = (): void => {
    if (committedRef.current) return
    committedRef.current = true
    onCancelEdit()
  }

  return (
    <div
      className={`account-item ${active ? 'active' : ''} ${editing ? 'editing' : ''}`}
      onClick={() => {
        if (!editing) onShow()
      }}
    >
      <div className="card-corner">
        <span
          className={`card-status-dot ${account.loggedIn ? 'on' : 'off'}`}
          title={account.loggedIn ? t.statusLoggedIn : t.statusLoggedOut}
        />
      </div>

      <div className="account-body">
        <div className={`avatar ${account.loggedIn ? 'logged-in' : ''}`}>
          {account.avatar ? (
            <img src={account.avatar} alt={account.label} />
          ) : (
            <span>{initial(account.label)}</span>
          )}
          {(account.unread ?? 0) > 0 && (
            <span className="unread-badge" title={t.unreadTooltip(account.unread)}>
              {account.unread > 99 ? '99+' : account.unread}
            </span>
          )}
        </div>
        <div className="account-meta">
          {editing ? (
            <input
              ref={inputRef}
              className="account-name-input"
              value={draft}
              onClick={(e) => e.stopPropagation()}
              onMouseDown={(e) => e.stopPropagation()}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                e.stopPropagation()
                if (e.key === 'Enter') commit()
                if (e.key === 'Escape') cancel()
              }}
              onBlur={commit}
            />
          ) : (
            <div
              className="account-label"
              onDoubleClick={(e) => {
                e.stopPropagation()
                onStartEdit()
              }}
              title={account.label}
            >
              {account.label}
            </div>
          )}
          <div className="account-site">
            {account.loggedIn ? t.loggedIn : t.loggedOut} · muse.ai
          </div>
        </div>
      </div>

      <div className="account-actions" onClick={(e) => e.stopPropagation()}>
        <button type="button" title={t.rename} onClick={onStartEdit}>
          ✎
        </button>
        <button type="button" title={t.openWindow} onClick={onOpenWindow}>
          ⧉
        </button>
        <button type="button" title={t.removeAccount} onClick={onRemove} className="danger">
          ✕
        </button>
      </div>
    </div>
  )
}
