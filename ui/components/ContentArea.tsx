import type { Account } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  accounts: Account[]
  activeId: string | null
  /** Ask for a proxy change on this account (opens the Change IP popup). */
  onChangeIp: (accountId: string) => void
}

/**
 * Empty content area shown next to the sidebar.
 *
 * Muse itself runs in its own windows (one per account, own profile and proxy),
 * so this main window is the control panel: accounts on the left, proxy pool,
 * popups and settings on top. The selected account's route is shown here with
 * its Change IP shortcut; once tabs/split view are ported, the Muse view sits
 * here instead.
 */
export function ContentArea({ accounts, activeId, onChangeIp }: Props): JSX.Element {
  const { t } = useI18n()
  const active = accounts.find((a) => a.id === activeId) ?? null
  if (!active) {
    return (
      <main className="content-area">
        <div className="content-hint">
          {accounts.length === 0 ? (
            <>
              <div className="content-hint-title">{t.noAccounts}</div>
              <div className="content-hint-text">{t.contentHintAdd}</div>
            </>
          ) : (
            <div className="content-hint-text">{t.contentHintPick}</div>
          )}
        </div>
      </main>
    )
  }

  return (
    <main className="content-area">
      <div className="content-hint">
        <div className="content-hint-title">{active.label}</div>
        <div className="content-hint-text">{t.viewInWindow}</div>
        <div className="content-route">
          <span className="content-route-label">{t.connection}</span>
          <span className="content-route-value">
            {active.proxyId ? t.viaProxy : t.directConnection}
          </span>
          <button
            type="button"
            className="content-route-btn"
            title={t.changeIp}
            onClick={() => onChangeIp(active.id)}
          >
            {t.changeIp}
          </button>
        </div>
      </div>
    </main>
  )
}
