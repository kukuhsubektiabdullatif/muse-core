import { useCallback, useMemo, useState } from 'react'
import type {
  VpsAuth,
  VpsExitIpResult,
  VpsInput,
  VpsMode,
  VpsProfileView,
  VpsState,
  VpsTunnelStatus
} from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  /** Current VPS state (profiles + settings), owned by App. */
  vps: VpsState
  status: VpsTunnelStatus
  onVps: (next: VpsState) => void
  onStatus: (next: VpsTunnelStatus) => void
  onClose: () => void
}

type Form = {
  id: string | null
  name: string
  mode: VpsMode
  host: string
  port: number
  user: string
  auth: VpsAuth
  keyPath: string
  localPort: number
  /** New password/token entered in this form (never loaded from the store). */
  secret: string
}

const MODES: { value: VpsMode; label: string; port: number }[] = [
  { value: 'ssh', label: 'SSH', port: 22 },
  { value: 'socks', label: 'SOCKS5', port: 1080 },
  { value: 'http', label: 'HTTP', port: 8080 }
]

const defaultPort = (mode: VpsMode): number => MODES.find((m) => m.value === mode)?.port ?? 22

/** Empty form for a brand-new SSH profile (defaults match Gemuse). */
function emptyForm(): Form {
  return {
    id: null,
    name: '',
    mode: 'ssh',
    host: '',
    port: 22,
    user: '',
    auth: 'password',
    keyPath: '',
    localPort: 0,
    secret: ''
  }
}

function formOf(profile: VpsProfileView): Form {
  return {
    id: profile.id,
    name: profile.name,
    mode: profile.mode,
    host: profile.host,
    port: profile.port,
    user: profile.user,
    auth: profile.auth,
    keyPath: profile.keyPath,
    localPort: profile.localPort,
    secret: ''
  }
}

type Confirm =
  | { kind: 'delete'; id: string; name: string }
  | { kind: 'clear-secret'; id: string }
  | null

/**
 * VPS screen (Gemuse feature #1): a table of saved VPS profiles like the proxy
 * pool, an "Add VPS" button that opens the profile form in a popup, the
 * tunnel status/path and the global "Wajib lewat VPS" / "autoConnect" switches.
 */
export function VpsPanel({ vps, status, onVps, onStatus, onClose }: Props): JSX.Element {
  const { t } = useI18n()
  const [editing, setEditing] = useState<{ id: string | null } | null>(null)
  const [form, setForm] = useState<Form>(emptyForm)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [panelNote, setPanelNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [exitIp, setExitIp] = useState<VpsExitIpResult | null>(null)
  const [confirm, setConfirm] = useState<Confirm>(null)
  const [showSecret, setShowSecret] = useState(false)
  // Impor Webshare (fitur #2): API key hanya hidup di state lokal popup ini
  // sampai permintaan impor selesai, lalu dikosongkan (tidak pernah disimpan).
  const [webshareOpen, setWebshareOpen] = useState(false)
  const [webshareKey, setWebshareKey] = useState('')
  const [webshareCountry, setWebshareCountry] = useState('')
  const [webshareBusy, setWebshareBusy] = useState(false)
  const [webshareNote, setWebshareNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)

  const online = status.state === 'online'
  const connecting = status.state === 'connecting'
  const tunnelBusy = online || connecting
  const activeName = useMemo(() => {
    const id = status.profileId ?? vps.selected
    return vps.profiles.find((p) => p.id === id)?.name ?? ''
  }, [status.profileId, vps.profiles, vps.selected])
  const selectedProfile = useMemo(
    () => vps.profiles.find((p) => p.id === form.id) ?? null,
    [vps, form.id]
  )

  const patch = (p: Partial<Form>): void => setForm((f) => ({ ...f, ...p }))

  const openAdd = (): void => {
    setForm(emptyForm())
    setShowSecret(false)
    setNote(null)
    setExitIp(null)
    setEditing({ id: null })
  }

  const openEdit = (profile: VpsProfileView): void => {
    setForm(formOf(profile))
    setShowSecret(false)
    setNote(null)
    setExitIp(null)
    setEditing({ id: profile.id })
  }

  const closeModal = (): void => {
    if (busy) return
    setEditing(null)
    setNote(null)
    setExitIp(null)
  }

  const openWebshare = (): void => {
    setWebshareKey('')
    setWebshareCountry('')
    setWebshareNote(null)
    setWebshareOpen(true)
  }

  const closeWebshare = (): void => {
    if (webshareBusy) return
    setWebshareOpen(false)
    setWebshareKey('')
    setWebshareCountry('')
    setWebshareNote(null)
  }

  /** Impor Webshare: API key dipakai sekali, lalu langsung dihapus dari memori UI. */
  const runWebshare = async (): Promise<void> => {
    if (webshareBusy) return
    // Running the import again after a failure re-uses the same key only when
    // it is still in the field; errors clear the field for the next paste.
    if (!webshareKey.trim()) {
      setWebshareNote({ kind: 'err', text: t.vpsWebshareApiKey })
      return
    }
    setWebshareBusy(true)
    setWebshareNote(null)
    setPanelNote(null)
    const key = webshareKey.trim()
    try {
      const next = await window.muse.importVpsWebshare(key, webshareCountry.trim() || undefined)
      onVps(next)
      setWebshareKey('')
      setWebshareOpen(false)
      const added = next.profiles.find((p) => p.id === next.selected) ?? next.profiles[next.profiles.length - 1]
      setPanelNote({
        kind: 'ok',
        text: added ? `${t.vpsWebshareAdded} ${added.name}` : t.vpsSaved
      })
    } catch (err) {
      // Keep the key out of React state after the attempt; the user pastes
      // again (a Webshare key is shown once on the dashboard anyway).
      setWebshareKey('')
      setWebshareNote({ kind: 'err', text: String(err) })
    } finally {
      setWebshareBusy(false)
    }
  }

  const changeMode = (mode: VpsMode): void => {
    setForm((f) => ({ ...f, mode, port: defaultPort(mode) }))
  }

  const pickKeyFile = async (): Promise<void> => {
    try {
      const path = await window.muse.pickVpsKeyFile()
      if (path) patch({ keyPath: path })
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    }
  }

  const buildInput = (): VpsInput => ({
    id: form.id,
    name: form.name,
    mode: form.mode,
    host: form.host,
    port: Number(form.port) || 0,
    user: form.user,
    auth: form.auth,
    keyPath: form.keyPath,
    localPort: Number(form.localPort) || 0
  })

  const save = useCallback(
    async (connect: boolean): Promise<void> => {
      if (busy) return
      setBusy(true)
      setNote(null)
      try {
        const next = await window.muse.saveVps(buildInput(), form.secret || undefined)
        onVps(next)
        const knownIds = new Set(vps.profiles.map((p) => p.id))
        // A brand-new profile may not be selected yet (only the first one is);
        // locate it by id diff, falling back to the current selection.
        const saved =
          (form.id ? next.profiles.find((p) => p.id === form.id) : null) ??
          next.profiles.find((p) => !knownIds.has(p.id)) ??
          next.profiles.find((p) => p.id === next.selected) ??
          next.profiles[next.profiles.length - 1] ??
          null
        if (saved) {
          setForm(formOf(saved))
          setEditing({ id: saved.id })
        }
        if (connect) {
          const target = saved?.id ?? form.id
          if (target) {
            try {
              const st = await window.muse.connectVps(target)
              onStatus(st)
              setEditing(null)
            } catch (err) {
              // Keep the profile saved even when connecting failed (bad
              // password, unreachable host, canceled fingerprint...).
              onStatus(await window.muse.getVpsStatus())
              setNote({ kind: 'err', text: String(err) })
            }
          } else {
            setNote({ kind: 'ok', text: t.vpsSaved })
          }
        } else {
          setEditing(null)
          setPanelNote({ kind: 'ok', text: t.vpsSaved })
        }
      } catch (err) {
        setNote({ kind: 'err', text: String(err) })
      } finally {
        setBusy(false)
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [busy, form, vps.profiles, onVps, onStatus, t]
  )

  /** Row/banner connect for a specific profile. */
  const connectProfile = async (id: string): Promise<void> => {
    if (busy) return
    setBusy(true)
    setPanelNote(null)
    try {
      const st = await window.muse.connectVps(id)
      onStatus(st)
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
      onStatus(await window.muse.getVpsStatus())
    } finally {
      setBusy(false)
    }
  }

  const disconnect = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    setPanelNote(null)
    setNote(null)
    setExitIp(null)
    try {
      await window.muse.disconnectVps()
      onStatus(await window.muse.getVpsStatus())
    } catch (err) {
      if (editing) setNote({ kind: 'err', text: String(err) })
      else setPanelNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const testExitIp = async (): Promise<void> => {
    if (busy) return
    setBusy(true)
    setNote(null)
    setExitIp(null)
    try {
      const res = await window.muse.testVpsExitIp()
      setExitIp(res)
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const toggleRequired = async (): Promise<void> => {
    try {
      onVps(await window.muse.setVpsRequired(!vps.required))
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
    }
  }

  const toggleAutoConnect = async (): Promise<void> => {
    try {
      onVps(await window.muse.setVpsAutoConnect(!vps.autoConnect))
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
    }
  }

  const runConfirm = async (): Promise<void> => {
    const current = confirm
    setConfirm(null)
    if (!current) return
    setBusy(true)
    try {
      if (current.kind === 'delete') {
        const next = await window.muse.deleteVps(current.id)
        onVps(next)
        if (editing && form.id === current.id) {
          setEditing(null)
          setNote(null)
        }
        setExitIp(null)
        setPanelNote({ kind: 'ok', text: t.vpsDeleted })
      } else if (current.kind === 'clear-secret') {
        onVps(await window.muse.clearVpsSecret(current.id))
        setNote({ kind: 'ok', text: t.vpsSecretCleared })
      }
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const profileState = (p: VpsProfileView): 'online' | 'connecting' | 'error' | 'off' => {
    if (status.profileId !== p.id) return 'off'
    if (status.state === 'online') return 'online'
    if (status.state === 'connecting') return 'connecting'
    if (status.state === 'error') return 'error'
    return 'off'
  }

  const modeLabel = (mode: VpsMode): string =>
    mode === 'ssh' ? t.vpsModeSsh : mode === 'socks' ? t.vpsModeSocks : t.vpsModeHttp

  const stateText = (s: 'online' | 'connecting' | 'error' | 'off'): string =>
    s === 'online'
      ? t.vpsOnline
      : s === 'connecting'
        ? t.vpsConnecting
        : s === 'error'
          ? t.vpsError
          : t.vpsOff

  const statusText = (): string => {
    if (online) return t.vpsOnline
    if (connecting) return t.vpsConnecting
    if (status.state === 'error') return status.error ?? t.vpsFailed
    return t.vpsOff
  }

  const showAuth = form.mode === 'ssh'
  const secretLabel = form.mode === 'ssh' ? t.vpsPassword : t.vpsProxySecret

  return (
    <section className="proxy-pool-panel vps-panel" aria-label={t.vpsTitle}>
      <header className="proxy-pool-header">
        <span className="proxy-pool-title">{t.vpsTitle}</span>
        <div className="proxy-pool-head-actions">
          <button
            type="button"
            className="pool-import-toggle vps-webshare-btn"
            disabled={busy}
            title={t.vpsWebshareHint}
            onClick={openWebshare}
          >
            {t.vpsWebshare}
          </button>
          <button
            type="button"
            className="pool-probe-all"
            disabled={busy}
            onClick={openAdd}
          >
            + {t.vpsAdd}
          </button>
          <button
            type="button"
            className="proxy-pool-close"
            title={t.close}
            aria-label={t.close}
            onClick={onClose}
          >
            ✕
          </button>
        </div>
      </header>

      {panelNote ? (
        <div className={`vps-panel-note ${panelNote.kind}`} role="status">
          <span>{panelNote.text}</span>
          <button
            type="button"
            className="pool-json-note-close"
            aria-label={t.close}
            onClick={() => setPanelNote(null)}
          >
            ✕
          </button>
        </div>
      ) : null}

      {vps.profiles.length > 0 ? (
        <>
          {/* Path + status */}
          <div className="vps-path vps-panel-path">
            <span className="vps-path-node">{t.vpsThisDevice}</span>
            <span className="vps-path-arrow">→</span>
            <span className={`vps-path-node ${online ? 'on' : ''}`}>
              {online && activeName ? activeName : t.vpsTunnelNode}
            </span>
            <span className="vps-path-arrow">→</span>
            <span className="vps-path-node">Muse</span>
            <span className={`vps-state-badge s-${status.state}`}>{statusText()}</span>
          </div>

          {online || connecting ? (
            <div className="vps-banner on">
              <span>
                {connecting
                  ? `${t.vpsConnecting} ${activeName}`
                  : `${t.vpsActiveBanner} ${activeName}`}
              </span>
              <button type="button" className="pool-probe-all" disabled={busy} onClick={() => void disconnect()}>
                {t.vpsDisconnect}
              </button>
            </div>
          ) : null}

          {status.state === 'error' && status.error ? (
            <div className="vps-banner err" role="alert">
              <span>{status.error}</span>
              <button
                type="button"
                className="pool-probe-all"
                disabled={busy}
                onClick={() => void connectProfile(status.profileId ?? vps.selected ?? '')}
              >
                {t.vpsReconnect}
              </button>
            </div>
          ) : null}
        </>
      ) : null}

      <div className="pool-table-wrap">
        <table className="pool-table vps-table">
          <thead>
            <tr>
              <th>{t.vpsColName}</th>
              <th>{t.vpsMode}</th>
              <th>{t.vpsHost}</th>
              <th>{t.vpsPort}</th>
              <th>{t.vpsColUser}</th>
              <th>{t.colStatus}</th>
              <th>{t.vpsActions}</th>
            </tr>
          </thead>
          <tbody>
            {vps.profiles.length === 0 ? (
              <tr>
                <td colSpan={7} className="vps-empty-cell">
                  {t.vpsEmpty}
                </td>
              </tr>
            ) : (
              vps.profiles.map((p) => {
                const st = profileState(p)
                const isActive = status.profileId === p.id && tunnelBusy
                return (
                  <tr key={p.id}>
                    <td className="vps-name-cell">
                      <button
                        type="button"
                        className="vps-name-btn"
                        title={t.vpsEdit}
                        onClick={() => openEdit(p)}
                      >
                        {p.name}
                      </button>
                    </td>
                    <td>{modeLabel(p.mode)}</td>
                    <td className="pool-host" title={p.host}>
                      {p.host}
                    </td>
                    <td>{p.port}</td>
                    <td className="vps-user-cell" title={p.user}>
                      {p.user || <span className="dim">—</span>}
                    </td>
                    <td>
                      <span className={`vps-state-badge s-${st}`}>{stateText(st)}</span>
                    </td>
                    <td className="vps-row-actions">
                      {st === 'online' || st === 'connecting' ? (
                        <button
                          type="button"
                          className="vps-row-btn"
                          disabled={busy}
                          title={t.vpsDisconnect}
                          aria-label={t.vpsDisconnect}
                          onClick={() => void disconnect()}
                        >
                          ■
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="vps-row-btn"
                          disabled={busy || (tunnelBusy && !isActive)}
                          title={tunnelBusy && !isActive ? t.vpsDisconnectFirst : t.vpsConnect}
                          aria-label={t.vpsConnect}
                          onClick={() => void connectProfile(p.id)}
                        >
                          ▶
                        </button>
                      )}
                      <button
                        type="button"
                        className="vps-row-btn"
                        disabled={busy}
                        title={t.vpsEdit}
                        aria-label={t.vpsEdit}
                        onClick={() => openEdit(p)}
                      >
                        ✎
                      </button>
                      <button
                        type="button"
                        className="vps-row-btn danger"
                        disabled={busy}
                        title={t.vpsDelete}
                        aria-label={t.vpsDelete}
                        onClick={() => setConfirm({ kind: 'delete', id: p.id, name: p.name })}
                      >
                        ✕
                      </button>
                    </td>
                  </tr>
                )
              })
            )}
          </tbody>
        </table>
      </div>

      {vps.profiles.length > 0 ? (
        <div className="vps-panel-settings">
          <label className="vps-setting-row" title={t.vpsRequiredHint}>
            <span className="vps-setting-label">{t.vpsRequired}</span>
            <button
              type="button"
              role="switch"
              aria-checked={vps.required}
              aria-label={t.vpsRequired}
              className={`toggle ${vps.required ? 'on' : ''}`}
              onClick={() => void toggleRequired()}
            >
              <span className="toggle-knob" />
            </button>
          </label>
          <label className="vps-setting-row" title={t.vpsAutoConnectHint}>
            <span className="vps-setting-label">{t.vpsAutoConnect}</span>
            <button
              type="button"
              role="switch"
              aria-checked={vps.autoConnect}
              aria-label={t.vpsAutoConnect}
              className={`toggle ${vps.autoConnect ? 'on' : ''}`}
              onClick={() => void toggleAutoConnect()}
            >
              <span className="toggle-knob" />
            </button>
          </label>
        </div>
      ) : null}

      {webshareOpen ? (
        <div
          className="modal-overlay vps-form-overlay"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) closeWebshare()
          }}
        >
          <div className="modal vps-form-modal vps-webshare-modal" role="dialog" aria-modal="true">
            <div className="modal-head">
              <div className="modal-title">{t.vpsWebshareTitle}</div>
              <button
                type="button"
                className="modal-close"
                aria-label={t.close}
                disabled={webshareBusy}
                onClick={closeWebshare}
              >
                ✕
              </button>
            </div>

            <div className="vps-form">
              <label className="modal-field-label" htmlFor="webshare-key">{t.vpsWebshareApiKey}</label>
              <input
                id="webshare-key"
                className="modal-input"
                type="password"
                value={webshareKey}
                onChange={(e) => setWebshareKey(e.target.value)}
                placeholder={t.vpsWebshareApiKeyPlaceholder}
                autoComplete="off"
                spellCheck={false}
                disabled={webshareBusy}
              />
              <div className="modal-hint vps-webshare-hint">{t.vpsWebshareApiKeyHint}</div>
              <button
                type="button"
                className="vps-link"
                disabled={webshareBusy}
                onClick={() => void window.muse.openExternal('https://dashboard.webshare.io/userapi/keys')}
              >
                {t.vpsWebshareGetKey}
              </button>

              <label className="modal-field-label" htmlFor="webshare-country">{t.vpsWebshareCountry}</label>
              <input
                id="webshare-country"
                className="modal-input"
                value={webshareCountry}
                maxLength={2}
                onChange={(e) => setWebshareCountry(e.target.value.toUpperCase())}
                placeholder={t.vpsWebshareCountryPlaceholder}
                autoComplete="off"
                spellCheck={false}
                disabled={webshareBusy}
              />
              <div className="modal-hint vps-webshare-hint">{t.vpsWebshareCountryHint}</div>

              {webshareNote ? (
                <div className={`vps-note ${webshareNote.kind}`} role="status">
                  {webshareNote.text}
                </div>
              ) : null}

              <div className="vps-actions">
                <button
                  type="button"
                  className="modal-btn primary"
                  disabled={webshareBusy || !webshareKey.trim()}
                  onClick={() => void runWebshare()}
                >
                  {webshareBusy ? t.vpsWebshareRunning : t.vpsWebshareRun}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={webshareBusy}
                  onClick={closeWebshare}
                >
                  {t.cancel}
                </button>
              </div>
            </div>
          </div>
        </div>
      ) : null}

      {editing ? (
        <div
          className="modal-overlay vps-form-overlay"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) closeModal()
          }}
        >
          <div className="modal vps-form-modal" role="dialog" aria-modal="true">
            <div className="modal-head">
              <div className="modal-title">{form.id ? t.vpsEditTitle : t.vpsAddTitle}</div>
              <button
                type="button"
                className="modal-close"
                aria-label={t.close}
                disabled={busy}
                onClick={closeModal}
              >
                ✕
              </button>
            </div>

            <div className="vps-form">
              <label className="modal-field-label" htmlFor="vps-name">{t.vpsName}</label>
              <input
                id="vps-name"
                className="modal-input"
                value={form.name}
                maxLength={60}
                onChange={(e) => patch({ name: e.target.value })}
                placeholder={t.vpsNamePlaceholder}
              />

              <div className="modal-field-label">{t.vpsMode}</div>
              <div className="segmented vps-segmented" role="radiogroup" aria-label={t.vpsMode}>
                {MODES.map((m) => (
                  <button
                    key={m.value}
                    type="button"
                    role="radio"
                    aria-checked={form.mode === m.value}
                    className={form.mode === m.value ? 'active' : ''}
                    onClick={() => changeMode(m.value)}
                  >
                    {m.label === 'SSH' ? t.vpsModeSsh : m.label === 'SOCKS5' ? t.vpsModeSocks : t.vpsModeHttp}
                  </button>
                ))}
              </div>

              <div className="vps-grid">
                <div>
                  <label className="modal-field-label" htmlFor="vps-host">{t.vpsHost}</label>
                  <input
                    id="vps-host"
                    className="modal-input"
                    value={form.host}
                    onChange={(e) => patch({ host: e.target.value })}
                    placeholder="203.0.113.10 / vps.example.com"
                  />
                </div>
                <div>
                  <label className="modal-field-label" htmlFor="vps-port">{t.vpsPort}</label>
                  <input
                    id="vps-port"
                    className="modal-input"
                    type="number"
                    min={1}
                    max={65535}
                    value={form.port}
                    onChange={(e) => patch({ port: Number(e.target.value) })}
                  />
                </div>
              </div>

              {showAuth ? (
                <>
                  <label className="modal-field-label" htmlFor="vps-user">{t.vpsUser}</label>
                  <input
                    id="vps-user"
                    className="modal-input"
                    value={form.user}
                    onChange={(e) => patch({ user: e.target.value })}
                    placeholder="root"
                  />
                  <div className="modal-field-label">{t.vpsAuth}</div>
                  <div className="segmented vps-segmented" role="radiogroup" aria-label={t.vpsAuth}>
                    {(['password', 'key', 'agent'] as VpsAuth[]).map((a) => (
                      <button
                        key={a}
                        type="button"
                        role="radio"
                        aria-checked={form.auth === a}
                        className={form.auth === a ? 'active' : ''}
                        onClick={() => patch({ auth: a })}
                      >
                        {a === 'password' ? t.vpsAuthPassword : a === 'key' ? t.vpsAuthKey : t.vpsAuthAgent}
                      </button>
                    ))}
                  </div>
                  {form.auth === 'key' ? (
                    <>
                      <label className="modal-field-label" htmlFor="vps-key">{t.vpsKeyFile}</label>
                      <div className="vps-key-row">
                        <input
                          id="vps-key"
                          className="modal-input"
                          value={form.keyPath}
                          onChange={(e) => patch({ keyPath: e.target.value })}
                          placeholder="C:\\Users\\you\\.ssh\\id_ed25519"
                        />
                        <button type="button" className="pool-import-toggle" onClick={() => void pickKeyFile()}>
                          {t.vpsBrowse}
                        </button>
                      </div>
                    </>
                  ) : null}
                </>
              ) : null}

              <label className="modal-field-label" htmlFor="vps-secret">{secretLabel}</label>
              <div className="vps-secret-row">
                <input
                  id="vps-secret"
                  className="modal-input"
                  type={showSecret ? 'text' : 'password'}
                  value={form.secret}
                  onChange={(e) => patch({ secret: e.target.value })}
                  placeholder={
                    form.id && selectedProfile?.hasSecret ? t.vpsSecretStoredPlaceholder : t.vpsSecretPlaceholder
                  }
                  autoComplete="new-password"
                />
                <button
                  type="button"
                  className="pool-import-toggle"
                  onClick={() => setShowSecret((v) => !v)}
                  title={showSecret ? t.vpsHide : t.vpsShow}
                  aria-label={showSecret ? t.vpsHide : t.vpsShow}
                >
                  {showSecret ? t.vpsHide : t.vpsShow}
                </button>
              </div>
              {form.id && selectedProfile?.hasSecret ? (
                <button
                  type="button"
                  className="vps-link"
                  disabled={busy}
                  onClick={() => setConfirm({ kind: 'clear-secret', id: form.id as string })}
                >
                  {t.vpsClearSecret}
                </button>
              ) : null}

              <label className="modal-field-label" htmlFor="vps-local">{t.vpsLocalPort}</label>
              <input
                id="vps-local"
                className="modal-input"
                type="number"
                min={0}
                max={65535}
                value={form.localPort}
                onChange={(e) => patch({ localPort: Number(e.target.value) })}
              />
              <div className="modal-hint">{t.vpsLocalPortHint}</div>

              {note ? (
                <div className={`vps-note ${note.kind}`} role="status">
                  {note.text}
                </div>
              ) : null}

              {exitIp ? (
                <div className={`vps-exit ${exitIp.ok ? 'ok' : 'err'}`} role="status">
                  {exitIp.ok
                    ? `${t.vpsExitIp}: ${exitIp.ip ?? '—'}${exitIp.country ? ` · ${exitIp.country}` : ''}`
                    : `${t.vpsExitIpFailed} ${exitIp.error ?? ''}`}
                </div>
              ) : null}

              <div className="vps-actions">
                <button
                  type="button"
                  className="modal-btn primary"
                  disabled={busy}
                  onClick={() => void save(true)}
                >
                  {t.vpsSaveConnect}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy}
                  onClick={() => void save(false)}
                >
                  {t.vpsSave}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || !online}
                  title={online ? t.vpsTestExitIp : t.vpsNeedOnline}
                  onClick={() => void testExitIp()}
                >
                  {t.vpsTestExitIp}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || !online}
                  onClick={() => void disconnect()}
                >
                  {t.vpsDisconnect}
                </button>
                {form.id ? (
                  <button
                    type="button"
                    className="modal-btn danger"
                    disabled={busy}
                    onClick={() =>
                      setConfirm({
                        kind: 'delete',
                        id: form.id as string,
                        name: form.name || '—'
                      })
                    }
                  >
                    {t.vpsDelete}
                  </button>
                ) : null}
              </div>
            </div>
          </div>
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
              {confirm.kind === 'delete'
                ? t.vpsDeleteConfirmTitle(confirm.name || '—')
                : t.vpsClearSecretConfirmTitle}
            </div>
            <div className="modal-message">
              {confirm.kind === 'delete' ? t.vpsDeleteConfirmMessage : t.vpsClearSecretConfirmMessage}
            </div>
            <div className="modal-actions">
              <button type="button" className="modal-btn ghost" onClick={() => setConfirm(null)}>
                {t.cancel}
              </button>
              <button type="button" className="modal-btn danger" onClick={() => void runConfirm()}>
                {confirm.kind === 'delete' ? t.vpsDelete : t.vpsClearSecret}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </section>
  )
}
