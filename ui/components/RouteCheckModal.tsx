import { useCallback, useEffect, useState } from 'react'
import type { Account, RouteCheck } from '../types'
import { useI18n } from '../I18nContext'
import { formatClock, timezoneCity, utcOffsetLabel } from '../timezone'

type Props = {
  account: Account
  /** Localized country name for an ISO code, e.g. `SG` -> `Singapore`. */
  countryName?: (code: string) => string
  onClose: () => void
  /** User confirmed the route: open the account's Muse now. */
  onOpen: () => void
  /** Opens the Change IP popup instead (user wants another route). */
  onChangeRoute: () => void
}

/**
 * Pre-entry route check (fitur checker): before an account's Muse browser
 * opens, the core reads the exit IP + location + timezone through the account's
 * route (VPS tunnel / pool proxy / direct), and this dialog asks the user to
 * confirm them.
 */
export function RouteCheckModal({ account, countryName, onClose, onOpen, onChangeRoute }: Props): JSX.Element {
  const { t } = useI18n()
  const [res, setRes] = useState<RouteCheck | null>(null)
  const [loading, setLoading] = useState(true)

  const run = useCallback(async () => {
    setLoading(true)
    try {
      const out = await window.muse.checkRoute(account.id)
      setRes(out)
    } catch (err) {
      setRes({
        ok: false,
        ip: null,
        country: null,
        city: null,
        error: String(err),
        route: 'direct',
        routeLabel: '',
        timezone: null,
        autoTimezone: null,
        explicitTimezone: ''
      })
    } finally {
      setLoading(false)
    }
  }, [account.id])

  useEffect(() => {
    void run()
  }, [run])

  const tz = res?.timezone ?? null
  const now = new Date()
  const routeLabel = res
    ? res.route === 'vps'
      ? `${t.routeCheckRouteVps}${res.routeLabel ? `: ${res.routeLabel}` : ''}`
      : res.route === 'proxy'
        ? `${t.routeCheckRouteProxy}${res.routeLabel ? `: ${res.routeLabel}` : ''}`
        : t.routeCheckRouteDirect
    : '-'
  const loc = res
    ? res.country
      ? `${countryName ? countryName(res.country) : res.country} (${res.country})${res.city ? ` — ${res.city}` : ''}`
      : res.city || '—'
    : '—'

  return (
    <div className="modal-overlay content-overlay">
      <div className="modal route-check-modal" role="dialog" aria-modal="true" aria-label={t.routeCheckTitle}>
        <div className="modal-head">
          <div className="modal-title">{t.routeCheckTitle}</div>
          <button
            type="button"
            className="modal-close"
            title={t.cancel}
            aria-label={t.cancel}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <div className="modal-hint route-check-account">
          <b>{account.label || account.id}</b>
          <span>{t.routeCheckSub}</span>
        </div>

        {loading ? (
          <div className="route-check-loading">
            <span className="route-check-spinner" aria-hidden="true" />
            {t.routeCheckChecking}
          </div>
        ) : (
          <>
            <div className="route-check-rows">
              <div className="route-check-row">
                <span className="route-check-label">{t.routeCheckRoute}</span>
                <span className="route-check-value">
                  {routeLabel}
                  <button
                    type="button"
                    className="route-check-link"
                    onClick={() => {
                      onClose()
                      onChangeRoute()
                    }}
                  >
                    {t.changeIp}
                  </button>
                </span>
              </div>
              <div className="route-check-row">
                <span className="route-check-label">{t.routeCheckIp}</span>
                <span className="route-check-value route-check-mono">
                  {res?.ok ? res.ip ?? '—' : <span className="route-check-err">{t.routeCheckFailed}</span>}
                </span>
              </div>
              <div className="route-check-row">
                <span className="route-check-label">{t.routeCheckLocation}</span>
                <span className="route-check-value">{res?.ok ? loc : '—'}</span>
              </div>
              <div className="route-check-row">
                <span className="route-check-label">{t.routeCheckTimezone}</span>
                <span className="route-check-value" title={t.routeCheckTimezoneHint}>
                  {tz ? (
                    <>
                      <b>{formatClock(tz, now)}</b> · {timezoneCity(tz)} ({tz}) · {utcOffsetLabel(tz, now)}
                      <span className="route-check-tz-src">
                        {res?.explicitTimezone
                          ? t.tzLabel
                          : res?.autoTimezone
                            ? `${t.tzAutoShort}: ${timezoneCity(res.autoTimezone)}`
                            : t.tzPcClock}
                      </span>
                    </>
                  ) : (
                    t.routeCheckPcClock
                  )}
                </span>
              </div>
            </div>
            {!res?.ok ? (
              <div className="modal-hint modal-error route-check-error">{t.routeCheckError}</div>
            ) : null}
          </>
        )}

        <div className="modal-actions route-check-actions">
          <button
            type="button"
            className="modal-btn ghost"
            disabled={loading}
            title={t.routeCheckRetry}
            onClick={() => void run()}
          >
            ↻ {t.routeCheckRetry}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={loading}
            onClick={() => {
              onClose()
              onOpen()
            }}
          >
            {t.routeCheckOpen}
          </button>
        </div>
      </div>
    </div>
  )
}
