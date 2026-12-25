import { useCallback, useEffect, useState } from 'react'
import { useI18n } from '../I18nContext'

type Props = {
  /** Dipanggil setelah restore/undo berhasil agar pengaturan di modal ikut segar. */
  onRestored: () => void
}

type Confirm = 'create' | 'restore' | 'undo' | null

const MIN_PASSWORD = 8

/**
 * Atur (Settings) → Backup & restore: buat file `.musecorebackup`
 * terenkripsi, pulihkan dari file, atau batalkan restore terakhir.
 */
export function BackupSection({ onRestored }: Props): JSX.Element {
  const { t } = useI18n()
  const [password, setPassword] = useState('')
  const [confirmPass, setConfirmPass] = useState('')
  const [busy, setBusy] = useState(false)
  const [undoAvailable, setUndoAvailable] = useState(false)
  const [confirm, setConfirm] = useState<Confirm>(null)
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)

  const refreshUndo = useCallback(() => {
    window.muse
      .backupUndoStatus()
      .then(setUndoAvailable)
      .catch(() => setUndoAvailable(false))
  }, [])

  useEffect(() => {
    refreshUndo()
  }, [refreshUndo])

  const askCreate = (): void => {
    setNote(null)
    if (password.length < MIN_PASSWORD) {
      setNote({ kind: 'err', text: t.backupPasswordShort })
      return
    }
    if (password !== confirmPass) {
      setNote({ kind: 'err', text: t.backupPasswordMismatch })
      return
    }
    setConfirm('create')
  }

  const askRestore = (): void => {
    setNote(null)
    if (password.length === 0) {
      setNote({ kind: 'err', text: t.backupPasswordShort })
      return
    }
    setConfirm('restore')
  }

  const runCreate = async (): Promise<void> => {
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupCreate(password)
      if (res.ok) {
        const s = res.summary
        setNote({
          kind: 'ok',
          text: s ? t.backupCreated(s.accounts, s.proxies, s.profiles, res.path ?? '') : t.backupCanceled
        })
        setPassword('')
        setConfirmPass('')
      } else {
        setNote({
          kind: res.reason === 'canceled' ? 'err' : 'err',
          text: res.reason === 'canceled' ? t.backupCanceled : res.reason
        })
      }
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const runRestore = async (): Promise<void> => {
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupRestore(password)
      if (res.ok) {
        const s = res.summary
        setNote({
          kind: 'ok',
          text: s ? t.backupRestored(s.accounts, s.proxies, s.profiles) : t.backupUndone
        })
        setPassword('')
        setConfirmPass('')
        refreshUndo()
        onRestored()
      } else {
        setNote({
          kind: 'err',
          text: res.reason === 'canceled' ? t.backupCanceled : res.reason
        })
      }
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const runUndo = async (): Promise<void> => {
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupUndo()
      if (res.ok) {
        setNote({ kind: 'ok', text: t.backupUndone })
        refreshUndo()
        onRestored()
      } else {
        setNote({ kind: 'err', text: res.reason })
      }
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    } finally {
      setBusy(false)
    }
  }

  const runConfirm = async (): Promise<void> => {
    const current = confirm
    setConfirm(null)
    if (current === 'create') await runCreate()
    else if (current === 'restore') await runRestore()
    else if (current === 'undo') await runUndo()
  }

  const confirmText =
    confirm === 'create'
      ? t.backupConfirmCreate
      : confirm === 'restore'
        ? `${t.backupConfirmRestore} ${t.backupNoteRestore}`
        : t.backupConfirmUndo

  const confirmAction =
    confirm === 'create' ? t.backupCreate : confirm === 'restore' ? t.backupRestore : t.backupUndo

  return (
    <div className="settings-section backup-section">
      <div className="settings-section-title">{t.backupTitle}</div>
      <div className="backup-desc">{t.backupDesc}</div>

      <label className="backup-field">
        <span className="backup-label">{t.backupPassword}</span>
        <input
          type="password"
          value={password}
          placeholder={t.backupPasswordPlaceholder}
          autoComplete="new-password"
          onChange={(e) => setPassword(e.target.value)}
          disabled={busy}
        />
      </label>
      <label className="backup-field">
        <span className="backup-label">{t.backupPasswordConfirm}</span>
        <input
          type="password"
          value={confirmPass}
          placeholder={t.backupPasswordPlaceholder}
          autoComplete="new-password"
          onChange={(e) => setConfirmPass(e.target.value)}
          disabled={busy}
        />
      </label>
      <div className="backup-hint">{t.backupPasswordHint}</div>

      <div className="backup-actions">
        <button
          type="button"
          className="pool-import-toggle"
          disabled={busy}
          onClick={askCreate}
        >
          {t.backupCreate}
        </button>
        <button
          type="button"
          className="pool-import-toggle"
          disabled={busy}
          title={t.backupNoteRestore}
          onClick={askRestore}
        >
          {t.backupRestore}
        </button>
        <button
          type="button"
          className="pool-import-toggle"
          disabled={busy || !undoAvailable}
          title={t.backupNoteUndo}
          onClick={() => {
            setNote(null)
            setConfirm('undo')
          }}
        >
          {t.backupUndo}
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
            <div className="modal-title">{t.backupConfirmTitle}</div>
            <div className="modal-message">{confirmText}</div>
            <div className="modal-actions">
              <button type="button" className="modal-btn ghost" onClick={() => setConfirm(null)}>
                {t.cancel}
              </button>
              <button
                type="button"
                className={`modal-btn ${confirm === 'undo' ? 'danger' : 'primary'}`}
                onClick={() => void runConfirm()}
              >
                {confirmAction}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  )
}
