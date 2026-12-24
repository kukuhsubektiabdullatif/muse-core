import { useCallback, useEffect, useMemo, useState } from 'react'
import type {
  Account,
  VpsProfileView,
  VpsState,
  VpsTunnelStatus
} from '../types'
import { useI18n } from '../I18nContext'

type Confirm = { kind: 'delete' } | { kind: 'clear-secret' } | null

type Props = {
  vps: VpsState
  /** Live tunnel status per VPS profile (profileId -> status). */
  statuses: Record<string, VpsTunnelStatus>
  accounts: Account[]
  onVps: (next: VpsState) => void
  onStatuses: () => void
}

const OFF_STATUS: VpsTunnelStatus = {
  state: 'off',
  profileId: null,
  host: null,
  port: null,
  error: null
}

const MODE_LABEL: Record<
  VpsProfileView['mode'],
  'vpsModeSsh' | 'vpsModeSocks' | 'vpsModeHttp' | 'vpsModeVless' | 'vpsModeVmess'
> = {
  ssh: 'vpsModeSsh',
  socks: 'vpsModeSocks',
  http: 'vpsModeHttp',
  vless: 'vpsModeVless',
  vmess: 'vpsModeVmess'
}

const STATE_LABEL: Record<VpsTunnelStatus['state'], 'vpsOnline' | 'vpsConnecting' | 'vpsOff' | 'vpsError'> = {
  off: 'vpsOff',
  connecting: 'vpsConnecting',
  error: 'vpsError',
  online: 'vpsOnline'
}

/**
 * Atur (Settings) → VPS section: master actions that apply regardless of the
 * selected profile — disconnect the tunnel & clear the proxy route, or drop
 * the stored VPS password — exactly the two Gemuse "Atur" actions.
 *
 * Rendered by `SettingsModal`; all state comes from the VPS screen so the
 * two views never disagree.
 */
export function VpsSettingsSection({
  vps,
  statuses,
  accounts,
  onVps,
  onStatuses
}: Props): JSX.Element {
  const { t } = useI18n()
  const [confirm, setConfirm] = useState<Confirm>(null)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)

  const selected = useMemo(
    () => vps.profiles.find((p) => p.id === vps.selected) ?? null,
    [vps]
  )
  const status = selected ? statuses[selected.id] ?? OFF_STATUS : OFF_STATUS
  const online = status.state === 'online'
  /** Any account is actually bound to a VPS profile (uses the VPS route). */
  const usingVps = useMemo(() => {
    return accounts.some((a) => a.siap && !a.asleep && !!a.vpsId)
  }, [accounts])
  const anyTunnel = useMemo(() => Object.values(statuses).some((st) => st.state === 'online'), [statuses])

  const disconnect = useCallback(async () => {
    if (busy) return
    setBusy(true)
    setNote(null)
    try {
      await window.muse.disconnectVps()
      onStatuses()
      setNote({ kind: 'ok', text: t.vpsCleared })
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }, [busy, onStatuses, t])

  const clearSecret = useCallback(async () => {
    if (busy || !vps.selected) return
    setBusy(true)
    setNote(null)
    try {
      onVps(await window.muse.clearVpsSecret(vps.selected))
      setNote({ kind: 'ok', text: t.vpsSecretCleared })
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }, [busy, vps.selected, onVps, t])

  // The section has no state of its own to persist: reset a stale note when
  // the VPS state changes elsewhere (another window / the VPS screen).
  useEffect(() => {
    setNote(null)
  }, [vps.selected, status.state])

  const runConfirm = async (): Promise<void> => {
    const current = confirm
    setConfirm(null)
    if (!current) return
    if (current.kind === 'delete') await disconnect()
    else await clearSecret()
  }

  return (
    <div className="settings-section vps-settings-section">
      <div className="settings-section-title">{t.vpsTitle}</div>
      <div className="vps-settings-status">
        <span className={`vps-state-badge s-${status.state}`}>{t[STATE_LABEL[status.state]]}</span>
        <span className="vps-settings-profile">
          {selected ? `${selected.name} · ${t[MODE_LABEL[selected.mode]]}` : t.vpsNoProfile}
        </span>
      </div>
      <div className="vps-settings-actions">
        <button
          type="button"
          className="pool-import-toggle"
          disabled={busy || (!online && !usingVps && !anyTunnel)}
          title={t.vpsClearHint}
          onClick={() => setConfirm({ kind: 'delete' })}
        >
          {t.vpsClear}
        </button>
        <button
          type="button"
          className="pool-import-toggle"
          disabled={busy || !selected?.hasSecret}
          title={t.vpsClearSecretHint}
          onClick={() => setConfirm({ kind: 'clear-secret' })}
        >
          {t.vpsClearSecret}
        </button>
      </div>
      {note ? (
        <div className={`vps-note ${note.kind}`} role="status">
          {note.text}
        </div>
      ) : null}
      {confirm ? (
        <div
          className="modal-overlay vps-confirm-overlay"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setConfirm(null)
          }}
        >
          <div className="modal vps-confirm-modal" role="dialog" aria-modal="true">
            <div className="modal-title">
              {confirm.kind === 'delete' ? t.vpsClearConfirmTitle : t.vpsClearSecretConfirmTitle}
            </div>
            <div className="modal-message">
              {confirm.kind === 'delete' ? t.vpsClearConfirmMessage : t.vpsClearSecretConfirmMessage}
            </div>
            <div className="modal-actions">
              <button type="button" className="modal-btn ghost" onClick={() => setConfirm(null)}>
                {t.cancel}
              </button>
              <button type="button" className="modal-btn danger" onClick={() => void runConfirm()}>
                {confirm.kind === 'delete' ? t.vpsDisconnect : t.vpsClearSecret}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  )
}
