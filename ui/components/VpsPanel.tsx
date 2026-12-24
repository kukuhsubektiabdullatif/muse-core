import { useCallback, useMemo, useState } from 'react'
import type {
  Account,
  VpsAuth,
  VpsExitIpResult,
  VpsInput,
  VpsMode,
  VpsProfileView,
  VpsState,
  VpsTunnelStatus
} from '../types'
import { useI18n } from '../I18nContext'

const OFF_STATUS: VpsTunnelStatus = {
  state: 'off',
  profileId: null,
  host: null,
  port: null,
  error: null
}

type Props = {
  /** Current VPS state (profiles + settings), owned by App. */
  vps: VpsState
  /** Live status per profile id (profiles without a runner = off). */
  statuses: Record<string, VpsTunnelStatus>
  /** Accounts (to show which account uses/locks a profile). */
  accounts: Account[]
  onVps: (next: VpsState) => void
  /** Re-reads the live status map after connect/disconnect. */
  onStatuses: () => void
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
  /** ISO country of the VPS exit (2 letters, empty = unknown): default timezone. */
  negara: string
  /** New password/token entered in this form (never loaded from the store). */
  secret: string
}

const MODES: { value: VpsMode; port: number }[] = [
  { value: 'ssh', port: 22 },
  { value: 'socks', port: 1080 },
  { value: 'http', port: 8080 },
  { value: 'vless', port: 443 },
  { value: 'vmess', port: 443 }
]

const isXrayMode = (mode: VpsMode): boolean => mode === 'vless' || mode === 'vmess'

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
    negara: '',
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
    negara: profile.negara ?? '',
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
export function VpsPanel({ vps, statuses, accounts, onVps, onStatuses, onClose }: Props): JSX.Element {
  const { t } = useI18n()
  const [editing, setEditing] = useState<{ id: string | null } | null>(null)
  const [form, setForm] = useState<Form>(emptyForm)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [panelNote, setPanelNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const [exitIp, setExitIp] = useState<{ id: string; res: VpsExitIpResult } | null>(null)
  /** "Tes IP keluar" is running (connect/probe in progress). */
  const [exitBusy, setExitBusy] = useState(false)
  /** "Tes koneksi" result in the form: host/user/password check + Save turns blue on ok. */
  const [testConn, setTestConn] = useState<{
    status: 'idle' | 'testing' | 'ok' | 'err'
    message?: string
  }>({ status: 'idle' })
  const [testBusy, setTestBusy] = useState(false)
  const [confirm, setConfirm] = useState<Confirm>(null)
  const [showSecret, setShowSecret] = useState(false)
  // Impor Webshare (fitur #2): API key hanya hidup di state lokal popup ini
  // sampai permintaan impor selesai, lalu dikosongkan (tidak pernah disimpan).
  const [webshareOpen, setWebshareOpen] = useState(false)
  const [webshareKey, setWebshareKey] = useState('')
  const [webshareCountry, setWebshareCountry] = useState('')
  const [webshareBusy, setWebshareBusy] = useState(false)
  const [webshareNote, setWebshareNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)

  const online = vps.profiles.some((p) => (statuses[p.id] ?? OFF_STATUS).state === 'online')

  const statusOf = useCallback(
    (id: string): VpsTunnelStatus => statuses[id] ?? OFF_STATUS,
    [statuses]
  )
  /** First profile online (or connecting): shown on the path/banner. */
  const activeProfile = useMemo(() => {
    const onlineOne = vps.profiles.find((p) => statusOf(p.id).state === 'online')
    if (onlineOne) return onlineOne
    return vps.profiles.find((p) => statusOf(p.id).state === 'connecting') ?? null
  }, [vps.profiles, statusOf])
  const activeStatus = activeProfile ? statusOf(activeProfile.id) : OFF_STATUS
  const activeName = activeProfile?.name ?? ''
  const connecting = activeStatus.state === 'connecting'

  const accountLabel = useCallback(
    (id: string): string => {
      const found = accounts.find((a) => a.id === id)
      return found ? found.label || found.id : id
    },
    [accounts]
  )
  const accountNames = (ids: string[]): string => ids.map(accountLabel).join(', ')

  const selectedProfile = useMemo(
    () => vps.profiles.find((p) => p.id === form.id) ?? null,
    [vps, form.id]
  )

  const resetTestConn = (): void => setTestConn({ status: 'idle' })
  const patch = (p: Partial<Form>): void => {
    // Any connection field edited invalidates the last "Tes koneksi" result:
    // Save goes back to ghost until the connection is tested again.
    if (['mode', 'host', 'port', 'user', 'auth', 'keyPath', 'secret'].some((k) => k in p)) {
      resetTestConn()
    }
    setForm((f) => ({ ...f, ...p }))
  }

  const openAdd = (): void => {
    setForm(emptyForm())
    setShowSecret(false)
    setNote(null)
    setExitIp(null)
    setTestConn({ status: 'idle' })
    setEditing({ id: null })
  }

  const openEdit = (profile: VpsProfileView): void => {
    setForm(formOf(profile))
    setShowSecret(false)
    setNote(null)
    setExitIp(null)
    setTestConn({ status: 'idle' })
    setEditing({ id: profile.id })
  }

  const closeModal = (): void => {
    if (busy) return
    setEditing(null)
    setNote(null)
    setExitIp(null)
    setTestConn({ status: 'idle' })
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
    resetTestConn()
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

  const importLinkFile = async (): Promise<void> => {
    if (busy || testBusy || !isXrayMode(form.mode)) return
    setBusy(true)
    setNote(null)
    try {
      const next = await window.muse.importVpsLinkFile(form.mode === 'vless' ? 'vless' : 'vmess', {
        id: form.id,
        name: form.name.trim() || undefined,
        negara: form.negara.trim().toUpperCase() || undefined,
        localPort: Number(form.localPort) || 0
      })
      if (!next) return
      onVps(next)
      setEditing(null)
      setTestConn({ status: 'idle' })
      setPanelNote({ kind: 'ok', text: t.vpsLinkImported })
    } catch (err) {
      setNote({ kind: 'err', text: String(err).replace(/^Error:\s*/, '') })
    } finally {
      setBusy(false)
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
    localPort: Number(form.localPort) || 0,
    negara: form.negara.trim().toUpperCase()
  })

  /** Saves the form as-is; a brand-new profile is located by id diff. */
  const saveDraft = async (): Promise<string> => {
    const next = await window.muse.saveVps(buildInput(), form.secret || undefined)
    onVps(next)
    const knownIds = new Set(vps.profiles.map((p) => p.id))
    const saved =
      (form.id ? next.profiles.find((p) => p.id === form.id) : null) ??
      next.profiles.find((p) => !knownIds.has(p.id)) ??
      next.profiles.find((p) => p.id === next.selected) ??
      next.profiles[next.profiles.length - 1] ??
      null
    if (!saved) throw new Error(t.vpsSave)
    setForm(formOf(saved))
    setEditing({ id: saved.id })
    return saved.id
  }

  /** Save: stores the profile and closes the popup (blue once the test passed). */
  const save = async (): Promise<void> => {
    if (busy || testBusy) return
    setBusy(true)
    setNote(null)
    try {
      await saveDraft()
      setEditing(null)
      setTestConn({ status: 'idle' })
      setPanelNote({ kind: 'ok', text: t.vpsSaved })
    } catch (err) {
      setNote({ kind: 'err', text: String(err).replace(/^Error:\s*/, '') })
    } finally {
      setBusy(false)
    }
  }

  /**
   * Tes koneksi: verifies host/user/password with the form values, without
   * saving the profile.
   * - SSH: tries a throwaway tunnel with the typed host/user/password (host-key
   *   prompt still shows; password falls back to the stored secret when the
   *   form is left empty).
   * - SOCKS5 / HTTP: probes the exit through the typed proxy values.
   * Green "Connected" + Save turns blue on success; red error otherwise.
   */
  const testConnect = async (): Promise<void> => {
    if (busy || testBusy) return
    setBusy(true)
    setTestBusy(true)
    setNote(null)
    setExitIp(null)
    setTestConn({ status: 'testing' })
    try {
      if (form.mode === 'ssh') {
        const status = await window.muse.testVpsConnectDraft(buildInput(), form.secret || undefined)
        if (status.state === 'online') {
          setTestConn({ status: 'ok', message: t.vpsConnectOk })
        } else {
          setTestConn({
            status: 'err',
            message: `${t.vpsConnectFailed}: ${status.error || t.vpsConnectFailed}`
          })
        }
      } else {
        const res = await window.muse.testVpsExitIpDraft(buildInput(), form.secret || undefined)
        if (!res.ok) {
          setTestConn({
            status: 'err',
            message: `${t.vpsConnectFailed}: ${res.error || t.vpsExitIpFailed}`
          })
          return
        }
        setTestConn({
          status: 'ok',
          message: `${t.vpsConnectOk} - ${res.ip ?? '-'}${res.country ? ` · ${res.country}` : ''}`
        })
      }
    } catch (err) {
      setTestConn({
        status: 'err',
        message: `${t.vpsConnectFailed}: ${String(err).replace(/^Error:\s*/, '')}`
      })
    } finally {
      setTestBusy(false)
      setBusy(false)
    }
  }

  /** Row/banner connect for a specific profile. */
  const connectProfile = async (id: string): Promise<void> => {
    if (busy || !id) return
    setBusy(true)
    setPanelNote(null)
    try {
      await window.muse.connectVps(id)
      onVps(await window.muse.getVps())
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
    } finally {
      onStatuses()
      setBusy(false)
    }
  }

  /** Stops one profile's tunnel (the given id) or every tunnel. */
  const disconnect = async (profileId?: string): Promise<void> => {
    if (busy) return
    setBusy(true)
    setPanelNote(null)
    setNote(null)
    setExitIp(null)
    try {
      if (profileId) await window.muse.disconnectVpsProfile(profileId)
      else await window.muse.disconnectVps()
    } catch (err) {
      if (editing) setNote({ kind: 'err', text: String(err) })
      else setPanelNote({ kind: 'err', text: String(err) })
    } finally {
      onStatuses()
      setBusy(false)
    }
  }

  const testExitIp = async (profileId?: string): Promise<void> => {
    if (busy || exitBusy) return
    setBusy(true)
    setExitBusy(true)
    setNote(null)
    setExitIp(null)
    const total = { ok: false, ip: null, country: null, error: null } as VpsExitIpResult
    let id = profileId ?? form.id ?? ''
    try {
      // New profile: save it quietly first (keeps the popup open) so the
      // result can be attached and SSH can connect its tunnel.
      if (!id) {
        const next = await window.muse.saveVps(buildInput(), form.secret || undefined)
        onVps(next)
        const known = new Set(vps.profiles.map((p) => p.id))
        const saved =
          next.profiles.find((p) => !known.has(p.id)) ??
          next.profiles.find((p) => p.id === next.selected) ??
          next.profiles[next.profiles.length - 1] ??
          null
        if (saved) {
          id = saved.id
          setForm(formOf(saved))
          setEditing({ id: saved.id })
        }
        if (!id) throw new Error(t.vpsSave)
      }
      // SSH needs its tunnel online: connect it first (host-key prompt shows
      // if needed). SOCKS/HTTP profiles are probed straight from the form.
      const online = statusOf(id).state === 'online'
      if (form.mode === 'ssh' && !online) {
        await window.muse.connectVps(id)
        onStatuses()
      }
      const res =
        form.mode === 'ssh' || online
          ? await window.muse.testVpsExitIp(id)
          : await window.muse.testVpsExitIpDraft(buildInput(), form.secret || undefined)
      setExitIp({ id, res })
      if (res.ok) {
        onVps(await window.muse.getVps().catch(() => vps))
        if (form.mode === 'ssh') onStatuses()
      }
    } catch (err) {
      setExitIp({
        id,
        res: { ...total, error: String(err).replace(/^Error:\s*/, '') }
      })
      if (form.mode === 'ssh') onStatuses()
    } finally {
      setExitBusy(false)
      setBusy(false)
    }
  }

  /** Locks/unlocks a profile in the VPS table. */
  const toggleLock = async (profile: VpsProfileView): Promise<void> => {
    if (busy) return
    setBusy(true)
    setPanelNote(null)
    try {
      onVps(await window.muse.setVpsLock(profile.id, !profile.lockAt))
    } catch (err) {
      setPanelNote({ kind: 'err', text: String(err) })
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
    const st = statusOf(p.id)
    if (st.state === 'online') return 'online'
    if (st.state === 'connecting') return 'connecting'
    if (st.state === 'error') return 'error'
    return 'off'
  }

  const modeLabel = (mode: VpsMode): string =>
    mode === 'ssh'
      ? t.vpsModeSsh
      : mode === 'socks'
        ? t.vpsModeSocks
        : mode === 'http'
          ? t.vpsModeHttp
          : mode === 'vless'
            ? t.vpsModeVless
            : t.vpsModeVmess
  const fmtTime = (iso: string | null): string => {
    if (!iso) return '-'
    const d = new Date(iso)
    if (Number.isNaN(d.getTime())) return '-'
    return d.toLocaleString()
  }

  const stateText = (s: 'online' | 'connecting' | 'error' | 'off'): string =>
    s === 'online'
      ? t.vpsOnline
      : s === 'connecting'
        ? t.vpsConnecting
        : s === 'error'
          ? t.vpsError
          : t.vpsOff

  const statusText = (): string => {
    if (activeStatus.state === 'online') return t.vpsOnline
    if (activeStatus.state === 'connecting') return t.vpsConnecting
    if (activeStatus.state === 'error') return activeStatus.error ?? t.vpsFailed
    return t.vpsOff
  }

  const showAuth = form.mode === 'ssh'
  const isXray = isXrayMode(form.mode)
  const hasStoredSecretForMode = !!(
    form.id &&
    selectedProfile?.hasSecret &&
    selectedProfile.mode === form.mode
  )
  const secretLabel = isXray
    ? t.vpsLinkLabel(modeLabel(form.mode))
    : form.mode === 'ssh'
      ? t.vpsPassword
      : t.vpsProxySecret
  const selectedOnline = !!form.id && statusOf(form.id).state === 'online'
  void selectedOnline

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
            <span className={`vps-state-badge s-${activeStatus.state}`}>{statusText()}</span>
          </div>

          {online || connecting ? (
            <div className="vps-banner on">
              <span>
                {connecting
                  ? `${t.vpsConnecting} ${activeName}`
                  : `${t.vpsActiveBanner} ${activeName}`}
              </span>
              <button
                type="button"
                className="pool-probe-all"
                disabled={busy}
                onClick={() => void disconnect(activeProfile?.id)}
              >
                {t.vpsDisconnect}
              </button>
            </div>
          ) : null}

          {vps.profiles
            .filter((p) => statusOf(p.id).state === 'error' && statusOf(p.id).error)
            .map((p) => {
              const st = statusOf(p.id)
              return (
                <div key={p.id} className="vps-banner err" role="alert">
                  <span>
                    {p.name}: {st.error}
                  </span>
                  <button
                    type="button"
                    className="pool-probe-all"
                    disabled={busy}
                    onClick={() => void connectProfile(p.id)}
                  >
                    {t.vpsReconnect}
                  </button>
                </div>
              )
            })}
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
              <th>{t.vpsCountryShort}</th>
              <th>{t.vpsColUser}</th>
              <th>{t.colStatus}</th>
              <th>{t.vpsColUsage}</th>
              <th>{t.vpsColLock}</th>
              <th>{t.vpsActions}</th>
            </tr>
          </thead>
          <tbody>
            {vps.profiles.length === 0 ? (
              <tr>
                <td colSpan={10} className="vps-empty-cell">
                  {t.vpsEmpty}
                </td>
              </tr>
            ) : (
              vps.profiles.map((p) => {
                const st = profileState(p)
                const shared = p.dipakaiOleh.length > 1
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
                    <td title={p.negaraOtomatis ? t.vpsCountryAutoHint : undefined}>
                      {p.negara ? (
                        <>
                          {p.negara}
                          {p.negaraOtomatis ? <span className="vps-country-auto">{t.tzAutoShort}</span> : null}
                        </>
                      ) : (
                        <span className="dim">-</span>
                      )}
                    </td>
                    <td className="vps-user-cell" title={p.user}>
                      {p.user || <span className="dim">-</span>}
                    </td>
                    <td>
                      <span className={`vps-state-badge s-${st}`}>{stateText(st)}</span>
                    </td>
                    <td className="pool-holder" title={p.dipakaiOleh.length ? accountNames(p.dipakaiOleh) : t.vpsUsedByNone}>
                      {p.dipakaiOleh.length ? (
                        <span className="pool-holder-name">{accountNames(p.dipakaiOleh)}</span>
                      ) : (
                        <span className="dim">{t.vpsUsedByNone}</span>
                      )}
                    </td>
                    <td>
                      <button
                        type="button"
                        className={`pool-lock ${p.lockAt ? 'on' : ''}`}
                        disabled={busy}
                        title={
                          p.lockAt
                            ? t.vpsLockedByHint(accountLabel(p.lockAt), p.lockWaktu ? fmtTime(p.lockWaktu) : '-')
                            : shared
                              ? t.vpsSharedHint
                              : t.vpsLockHint
                        }
                        aria-label={t.vpsColLock}
                        aria-pressed={!!p.lockAt}
                        onClick={() => void toggleLock(p)}
                      >
                        {p.lockAt ? '🔒' : '🔓'}
                      </button>
                    </td>
                    <td className="vps-row-actions">
                      {st === 'online' || st === 'connecting' ? (
                        <button
                          type="button"
                          className="vps-row-btn"
                          disabled={busy}
                          title={t.vpsDisconnect}
                          aria-label={t.vpsDisconnect}
                          onClick={() => void disconnect(p.id)}
                        >
                          ⏻
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="vps-row-btn"
                          disabled={busy}
                          title={t.vpsConnectHint}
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
                        disabled={busy || !!p.lockAt || p.dipakaiOleh.length > 0}
                        title={
                          p.lockAt || p.dipakaiOleh.length > 0
                            ? t.vpsDeleteConfirmMessage
                            : t.vpsDelete
                        }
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
                placeholder={isXray ? t.vpsNameAutoPlaceholder : t.vpsNamePlaceholder}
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
                    {modeLabel(m.value)}
                  </button>
                ))}
              </div>

              {!isXray ? (
                <>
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

                  <label className="modal-field-label" htmlFor="vps-user">
                    {showAuth ? t.vpsUser : t.vpsProxyUser}
                  </label>
                  <input
                    id="vps-user"
                    className="modal-input"
                    value={form.user}
                    onChange={(e) => patch({ user: e.target.value })}
                    placeholder={showAuth ? 'root' : t.vpsProxyUser}
                  />
                </>
              ) : null}
              {showAuth ? (
                <>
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
                    hasStoredSecretForMode
                      ? isXray
                        ? t.vpsLinkStoredPlaceholder
                        : t.vpsSecretStoredPlaceholder
                      : isXray
                        ? form.mode === 'vless'
                          ? t.vpsLinkPlaceholderVless
                          : t.vpsLinkPlaceholderVmess
                        : t.vpsSecretPlaceholder
                  }
                  autoComplete="off"
                  spellCheck={false}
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
              {isXray ? (
                <div className="modal-hint">
                  {form.mode === 'vless' ? t.vpsLinkHintVless : t.vpsLinkHintVmess}
                </div>
              ) : null}
              {isXray || hasStoredSecretForMode ? (
                <div className="vps-link-row" style={{ marginTop: -2, marginBottom: 10 }}>
                  {isXray ? (
                    <button
                      type="button"
                      className="vps-link"
                      disabled={busy || testBusy}
                      onClick={() => void importLinkFile()}
                    >
                      {t.vpsImportLinkFile(modeLabel(form.mode))}
                    </button>
                  ) : null}
                  {hasStoredSecretForMode ? (
                    <button
                      type="button"
                      className="vps-link danger"
                      disabled={busy}
                      onClick={() => setConfirm({ kind: 'clear-secret', id: form.id as string })}
                    >
                      {isXray ? t.vpsClearLink(modeLabel(form.mode)) : t.vpsClearSecret}
                    </button>
                  ) : null}
                </div>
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

              <label className="modal-field-label" htmlFor="vps-negara">{t.vpsCountry}</label>
              <input
                id="vps-negara"
                className="modal-input vps-country-input"
                value={form.negara}
                maxLength={2}
                onChange={(e) => patch({ negara: e.target.value.toUpperCase().replace(/[^A-Z]/g, '') })}
                placeholder={t.vpsCountryPlaceholder}
              />
              <div className="modal-hint">{t.vpsCountryHint}</div>

              {note ? (
                <div className={`vps-note ${note.kind}`} role="status">
                  {note.text}
                </div>
              ) : null}

              {testConn.status === 'testing' ? (
                <div className="vps-note" role="status">
                  {t.vpsTestingConnect}
                </div>
              ) : null}
              {testConn.status === 'ok' ? (
                <div className="vps-exit ok" role="status">
                  {testConn.message || t.vpsConnectOk}
                </div>
              ) : null}
              {testConn.status === 'err' ? (
                <div className="vps-exit err" role="status">
                  {testConn.message || t.vpsConnectFailed}
                </div>
              ) : null}

              {exitBusy ? (
                <div className="vps-note" role="status">
                  {t.vpsExitChecking}
                </div>
              ) : null}
              {!exitBusy && exitIp && exitIp.res.ok ? (
                <div className="vps-exit ok" role="status">
                  {`${t.vpsExitIp}: ${exitIp.res.ip ?? '-'}${exitIp.res.country ? ` · ${exitIp.res.country}` : ''}`}
                </div>
              ) : null}
              {!exitBusy && exitIp && !exitIp.res.ok ? (
                <div className="vps-exit err" role="status">
                  {`${t.vpsExitIpFailed} ${exitIp.res.error ?? ''}`}
                </div>
              ) : null}
              <div className="vps-actions">
                <button
                  type="button"
                  className={`modal-btn ${
                    testConn.status === 'ok'
                      ? 'ok'
                      : testConn.status === 'err'
                        ? 'danger'
                        : 'ghost'
                  }`}
                  disabled={busy || testBusy}
                  onClick={() => void testConnect()}
                >
                  {testBusy
                    ? t.vpsTestingConnect
                    : testConn.status === 'ok'
                      ? t.vpsConnectOk
                      : testConn.status === 'err'
                        ? t.vpsConnectFailed
                        : t.vpsTestConnect}
                </button>
                <button
                  type="button"
                  className={`modal-btn ${testConn.status === 'ok' ? 'primary' : 'ghost'}`}
                  disabled={busy || testBusy}
                  onClick={() => void save()}
                >
                  {t.vpsSave}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || exitBusy}
                  title={t.vpsTestExitIp}
                  onClick={() => void testExitIp(form.id ?? undefined)}
                >
                  {exitBusy ? t.vpsExitChecking : t.vpsTestExitIp}
                </button>
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={busy || !selectedOnline}
                  onClick={() => void disconnect(form.id ?? undefined)}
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
