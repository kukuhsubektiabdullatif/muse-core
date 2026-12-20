import { useEffect, useMemo, useState } from 'react'
import type { VpsState, VpsTunnelStatus } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  vps: VpsState
  status: VpsTunnelStatus
  onVps: (next: VpsState) => void
  onStatus: (next: VpsTunnelStatus) => void
  /** Called after the tunnel is online (the route switched to VPS). */
  onConnected?: () => void
}

/**
 * Quick VPS route block inside the connection / Change IP popups.
 *
 * VPS is a global route above the per-account proxy pool, so the block keeps
 * the popup honest: the user sees whether the tunnel is active, can connect a
 * profile, and can disconnect to fall back to the account's own pool proxy.
 */
export function VpsQuickSection({ vps, status, onVps, onStatus, onConnected }: Props): JSX.Element {
  const { t } = useI18n()
  const [profileId, setProfileId] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const online = status.state === 'online'
  const connecting = status.state === 'connecting'
  const activeId = status.profileId ?? vps.selected ?? ''

  useEffect(() => {
    // Follow the live tunnel / selected profile when the popup opens or the
    // status changes elsewhere (another window, banner, VPS screen).
    setProfileId(activeId)
  }, [activeId])

  const activeName = useMemo(() => {
    const id = status.profileId ?? vps.selected
    return vps.profiles.find((p) => p.id === id)?.name ?? ''
  }, [status.profileId, vps.profiles, vps.selected])

  const chosen = vps.profiles.find((p) => p.id === profileId) ?? null

  const connect = async (): Promise<void> => {
    if (busy) return
    if (!chosen) {
      setError(t.changeVpsPick)
      return
    }
    setBusy(true)
    setError(null)
    try {
      const st = await window.muse.connectVps(chosen.id)
      onVps(await window.muse.getVps())
      onStatus(st)
      if (st.state === 'online') onConnected?.()
    } catch (err) {
      setError(String(err))
      onStatus(await window.muse.getVpsStatus())
    } finally {
      setBusy(false)
    }
  }

  const disconnect = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    setError(null)
    try {
      await window.muse.disconnectVps()
      onStatus(await window.muse.getVpsStatus())
    } catch (err) {
      setError(String(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="change-vps">
      <div className="change-vps-head">
        <span className="modal-field-label change-vps-label">{t.changeVpsSelect}</span>
        <span className={`vps-state-badge s-${status.state}`}>
          {online ? t.vpsOnline : connecting ? t.vpsConnecting : status.state === 'error' ? t.vpsError : t.vpsOff}
        </span>
      </div>
      <div className="change-vps-status" title={activeName || undefined}>
        {online || connecting
          ? activeName
            ? `${online ? t.vpsOnline : t.vpsConnecting} - ${activeName}`
            : online
              ? t.vpsOnline
              : t.vpsConnecting
          : status.state === 'error' && status.error
            ? status.error
            : vps.profiles.length === 0
              ? t.changeVpsEmpty
              : t.changeVpsOff}
      </div>

      <select
        id="change-vps-profile"
        className="modal-input modal-select change-vps-select"
        value={profileId}
        disabled={connecting || busy || vps.profiles.length === 0}
        onChange={(e) => {
          setProfileId(e.target.value)
          setError(null)
        }}
      >
        <option value="">{t.changeVpsNone}</option>
        {vps.profiles.map((p) => (
          <option key={p.id} value={p.id}>
            {`${p.name} · ${p.mode === 'ssh' ? t.vpsModeSsh : p.mode === 'socks' ? t.vpsModeSocks : t.vpsModeHttp} · ${p.host}`}
          </option>
        ))}
      </select>

      <div className="change-vps-hint">{t.changeVpsWins}</div>

      <div className="change-vps-actions">
        {online ? (
          <button type="button" className="modal-btn ghost" disabled={busy} onClick={() => void disconnect()}>
            {t.vpsDisconnect}
          </button>
        ) : (
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy || connecting || !chosen}
            title={online && profileId !== activeId ? t.vpsDisconnectFirst : undefined}
            onClick={() => void connect()}
          >
            {connecting ? t.vpsConnecting : t.changeVpsConnect}
          </button>
        )}
      </div>
      {error ? <div className="modal-hint modal-error change-vps-error">{error}</div> : null}
    </div>
  )
}
