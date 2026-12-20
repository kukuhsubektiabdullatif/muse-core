import type { VpsHostkeyPrompt } from '../types'
import { useI18n } from '../I18nContext'

type Props = {
  prompt: VpsHostkeyPrompt
  /** The tunnel is being disconnected / prompt is being answered. */
  busy?: boolean
  onAnswer: (accept: boolean) => void
}

/** Extracts the `SHA256:...` fingerprint line from the raw ssh prompt. */
function fingerprintOf(prompt: string): string | null {
  const match = prompt.match(/(SHA256:[A-Za-z0-9+/=]+|MD5:[0-9a-f:]+|[0-9a-f]{2}(?::[0-9a-f]{2}){15})/i)
  return match ? match[0] : null
}

/** Host part of the ssh prompt (`The authenticity of host 'x (1.2.3.4)'`). */
function hostOf(prompt: string): string | null {
  const match = prompt.match(/host '([^']+)'/)
  return match ? match[1] : null
}

/**
 * SSH host-key confirmation dialog (Gemuse "Autentikasi SSH"):
 * shows the fingerprint, Masuk / Percaya to trust it (`yes`) or Batal to refuse
 * (`no`, which stops the tunnel).
 */
export function HostkeyModal({ prompt, busy, onAnswer }: Props): JSX.Element {
  const { t } = useI18n()
  const fingerprint = fingerprintOf(prompt.prompt)
  const host = hostOf(prompt.prompt) ?? prompt.host ?? ''
  return (
    <div className="modal-overlay vps-hostkey-overlay">
      <div className="modal vps-hostkey-modal" role="dialog" aria-modal="true" aria-label={t.sshAuthTitle}>
        <div className="modal-title">{t.sshAuthTitle}</div>
        <div className="vps-hostkey-sub">{t.sshAuthHint}</div>
        <div className="vps-hostkey-facts">
          <span className="vps-hostkey-label">{t.sshHost}</span>
          <span className="vps-hostkey-value">{host}</span>
        </div>
        {fingerprint ? (
          <div className="vps-hostkey-fingerprint" title={fingerprint}>
            <span className="vps-hostkey-label">{t.sshFingerprint}</span>
            <code>{fingerprint}</code>
          </div>
        ) : (
          <pre className="vps-hostkey-raw">{prompt.prompt}</pre>
        )}
        <div className="vps-hostkey-actions">
          <button
            type="button"
            className="modal-btn ghost"
            disabled={busy}
            onClick={() => onAnswer(false)}
          >
            {t.cancel}
          </button>
          <button
            type="button"
            className="modal-btn primary"
            disabled={busy}
            onClick={() => onAnswer(true)}
          >
            {t.sshTrust}
          </button>
        </div>
      </div>
    </div>
  )
}
