import { useEffect, useMemo, useState } from 'react'
import type { ProxyEntryView, VpsState, VpsTunnelStatus } from '../types'
import { useI18n } from '../I18nContext'
import { VpsQuickSection } from './VpsQuickSection'

type Props = {
  /** New account the connection popup is being set up for. */
  accountId: string
  onClose: () => void
  /** Next without proxy: the account is kept and opens on the direct connection. */
  onDirect: () => void
  /** Confirm: the account is connected through the chosen pool entry (+ lock). */
  onConfirm: (proxyId: string, lock: boolean) => void
  /** Per-account VPS route shown in the same popup (like the proxy pool). */
  vps: VpsState
  statuses: Record<string, VpsTunnelStatus>
  onVps: (next: VpsState) => void
  onStatuses: () => void
  /** VPS binding of the account changed. */
  onAssigned: () => void
}

/**
 * Connection popup shown before a new account's login tab is created.
 *
 * The proxy is no longer typed by hand: it is picked from the proxy pool.
 * - Every entry still free for this account is listed (locked to this account
 *   or not used by anyone). An entry locked to another account is not offered.
 * - `Lock IP` keeps the entry for this account only; it is then never offered
 *   to the next account, and the lock is released if this account is deleted.
 * - `Next without proxy` keeps the account on the direct connection.
 * - The VPS block below offers the global tunnel route (connect a profile before
 *   confirming, or see that the VPS route already wins over the pool).
 */
export function ProxySetupModal({
  accountId,
  onClose,
  onDirect,
  onConfirm,
  vps,
  statuses,
  onVps,
  onStatuses,
  onAssigned
}: Props): JSX.Element {
  const { t } = useI18n()
  const [entries, setEntries] = useState<ProxyEntryView[] | null>(null)
  const [proxyId, setProxyId] = useState('')
  const [lock, setLock] = useState(false)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    let alive = true
    window.muse
      .listProxies()
      .then((list) => {
        if (alive) setEntries(list)
      })
      .catch(() => {
        if (alive) setEntries([])
      })
    return () => {
      alive = false
    }
  }, [])

  /**
   * Entries offered for the next account: free ones only. A locked entry is
   * bound to the account it was locked for, so it never shows up here again
   * (one lock per session).
   */
  const options = useMemo(() => (entries ?? []).filter((e) => !e.lockAt), [entries])

  const chosen = options.find((e) => e.id === proxyId) ?? null

  // Keep the selection valid when the list loads or changes.
  useEffect(() => {
    if (proxyId && !options.some((e) => e.id === proxyId)) {
      setProxyId('')
      setLock(false)
    }
  }, [options, proxyId])

  const onPick = (id: string): void => {
    setProxyId(id)
    // Only free entries are offered, so the switch always starts off; locking
    // is the user's choice.
    setLock(false)
  }

  const notice =
    entries && entries.length === 0
      ? t.popupPoolEmpty
      : entries && options.length === 0
        ? entries.some((e) => e.lockAt)
          ? t.lockLimit
          : t.popupHeld
        : null

  return (
    <div className="modal-overlay content-overlay">
      <div className="modal">
        <div className="modal-head">
          <div className="modal-title">{t.connection}</div>
          <button
            type="button"
            className="modal-close"
            title={t.cancel}
            aria-label={t.cancel}
            disabled={busy}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <label className="modal-field-label" htmlFor="popup-proxy">
          {t.popupProxy}
        </label>
        <select
          id="popup-proxy"
          className="modal-input modal-select"
          value={proxyId}
          onChange={(e) => onPick(e.target.value)}
        >
          <option value="">{t.popupDirect}</option>
          {options.map((e) => (
            <option key={e.id} value={e.id}>
              {`${e.host}:${e.port} · ${e.skema} · ${e.negara || '?'}${e.lockAt ? ' · 🔒' : ''}`}
            </option>
          ))}
        </select>
        {notice ? <div className="modal-hint">{notice}</div> : null}
        {!notice && !chosen && options.length > 0 ? (
          <div className="modal-hint">{t.popupPickHint}</div>
        ) : null}

        {chosen ? (
          <>
            <label className="modal-field-label">{t.popupCountry}</label>
            <input
              type="text"
              className="modal-input modal-input-locked"
              value={chosen.negara || '—'}
              readOnly
              disabled
              aria-readonly="true"
            />
            <div className="modal-hint">
              {chosen.probeTerakhir?.ipKeluar ? `IP ${chosen.probeTerakhir.ipKeluar}` : t.neverProbed}
            </div>

            <div className="popup-lock-row">
              <div className="popup-lock-text">
                <span className="popup-lock-label">{t.popupLock}</span>
                <span className="popup-lock-hint">{t.popupLockHint}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={lock}
                aria-label={t.popupLock}
                className={`popup-switch ${lock ? 'on' : ''}`}
                onClick={() => setLock((v) => !v)}
              >
                <span className="popup-switch-knob" />
              </button>
            </div>
          </>
        ) : null}

        <div className="modal-actions">
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy}
            onClick={() => {
              setBusy(true)
              onDirect()
            }}
          >
            {t.nextWithoutProxy}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={!chosen || busy}
            onClick={() => {
              if (!chosen) return
              setBusy(true)
              onConfirm(chosen.id, lock)
            }}
          >
            {t.confirm}
          </button>
        </div>

        <VpsQuickSection
          accountId={accountId}
          currentVpsId={null}
          vps={vps}
          statuses={statuses}
          onVps={onVps}
          onStatuses={onStatuses}
          onAssigned={onAssigned}
        />
      </div>
    </div>
  )
}
