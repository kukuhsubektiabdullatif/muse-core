import { useState } from 'react'
import { useI18n } from '../I18nContext'
import type { Account } from '../types'

type Props = {
  onClose: () => void
  accounts: Account[]
  activeId: string | null
  /** Tempel prompt ke kotak chat akun (tidak mengirim; user tekan Enter). */
  onSendToAccount: (accountId: string, text: string) => void
}

/** MCP connect prompt for Muse's official Custom Connector flow. */
export function mcpPrompt(name: string, url: string, auth: string): string {
  return [
    `Buatkan Custom Connector untuk MCP server remote ini, lalu hubungkan:`,
    `- Nama: ${name}`,
    `- Transport: remote streamable HTTP`,
    `- URL: ${url}`,
    `- Auth: ${auth}`,
    `Sesudah terhubung, daftar tool-nya dan panggil satu tool baca yang aman untuk membuktikan koneksinya jalan. Simpan koneksinya sebagai skill yang bisa dipakai ulang.`
  ].join('\n')
}

/** Only public https MCP endpoints can be reached by Muse's cloud VM. */
export function mcpUrlError(raw: string): 'invalid' | 'https' | 'local' | null {
  let u: URL
  try {
    u = new URL(raw.trim())
  } catch {
    return 'invalid'
  }
  if (u.protocol !== 'https:') return 'https'
  const host = u.hostname.toLowerCase()
  if (
    host === 'localhost' ||
    host.endsWith('.local') ||
    /^127\./.test(host) ||
    /^10\./.test(host) ||
    /^192\.168\./.test(host) ||
    /^172\.(1[6-9]|2\d|3[01])\./.test(host) ||
    host === '::1'
  ) {
    return 'local'
  }
  return null
}

/**
 * Panel "MCP & konektor". Connect MCP resmi terjadi di sisi akun Muse
 * (Settings > Connectors untuk bawaan Meta, Custom Connector lewat chat
 * untuk MCP remote), bukan di MuseRoom: aplikasi ini tidak menyimpan token
 * MCP dan tidak melewati OAuth. Panel ini menyediakan jalan resminya:
 * susun prompt connect lalu tempel ke chat akun yang dipilih.
 */
export function McpPanel({ onClose, accounts, activeId, onSendToAccount }: Props): JSX.Element {
  const { t } = useI18n()
  const [name, setName] = useState('')
  const [url, setUrl] = useState('')
  const [auth, setAuth] = useState<'oauth' | 'apikey' | 'none'>('oauth')
  const [accountId, setAccountId] = useState(activeId ?? accounts[0]?.id ?? '')
  const [note, setNote] = useState<string | null>(null)

  const err = url.trim() ? mcpUrlError(url) : null
  const ready = name.trim().length > 0 && url.trim().length > 0 && !err && !!accountId
  const authText =
    auth === 'oauth' ? 'OAuth (sign in saat diminta)' : auth === 'apikey' ? 'API key (minta lewat Secure Vault)' : 'tanpa auth'

  const paste = (): void => {
    if (!ready) return
    onSendToAccount(accountId, mcpPrompt(name.trim(), url.trim(), authText))
    setNote(t.mcpPasted)
  }

  return (
    <section className="proxy-pool-panel mcp-panel" aria-label={t.mcpTitle}>
      <header className="proxy-pool-header">
        <span className="proxy-pool-title">{t.mcpTitle}</span>
        <button type="button" className="proxy-pool-close" onClick={onClose} aria-label={t.close}>
          ✕
        </button>
      </header>
      <div className="mcp-body">
        <p className="mcp-note">{t.mcpExplain}</p>
        <p className="mcp-note">{t.mcpBuiltin}</p>
        <label className="mcp-field">
          <span>{t.mcpName}</span>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="mis. github" />
        </label>
        <label className="mcp-field">
          <span>{t.mcpUrl}</span>
          <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://…/mcp" inputMode="url" />
        </label>
        {err ? (
          <p className="mcp-error" role="alert">
            {err === 'local' ? t.mcpUrlLocal : err === 'https' ? t.mcpUrlHttps : t.mcpUrlInvalid}
          </p>
        ) : null}
        <label className="mcp-field">
          <span>{t.mcpAuth}</span>
          <select value={auth} onChange={(e) => setAuth(e.target.value as typeof auth)}>
            <option value="oauth">{t.mcpAuthOauth}</option>
            <option value="apikey">{t.mcpAuthKey}</option>
            <option value="none">{t.mcpAuthNone}</option>
          </select>
        </label>
        <label className="mcp-field">
          <span>{t.mcpAccount}</span>
          <select value={accountId} onChange={(e) => setAccountId(e.target.value)}>
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {a.label}
              </option>
            ))}
          </select>
        </label>
        <button type="button" className="mcp-paste" disabled={!ready} onClick={paste}>
          {t.mcpPaste}
        </button>
        <p className="mcp-note">{t.mcpAfterPaste}</p>
        {note ? (
          <p className="mcp-ok" role="status">
            {note}
          </p>
        ) : null}
      </div>
    </section>
  )
}
