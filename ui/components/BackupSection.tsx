import { useCallback, useEffect, useState } from 'react'
import { useI18n } from '../I18nContext'

type Props = {
  /** Dipanggil setelah restore/undo berhasil agar pengaturan di modal ikut segar. */
  onRestored: () => void
}

type Action = 'create' | 'restore' | 'undo' | null

const MIN_PASSWORD = 8

/**
 * Popup Backup & restore: buat file `.musecorebackup` terenkripsi, pulihkan
 * dari file, atau batalkan restore terakhir. Form aksi muncul inline di
 * bagian ini (tanpa popup bertumpuk). Alur restore: pilih file dulu (header
 * dicek tanpa password), baru minta password file itu.
 */
export function BackupSection({ onRestored }: Props): JSX.Element {
  const { t } = useI18n()
  const [password, setPassword] = useState('')
  const [confirmPass, setConfirmPass] = useState('')
  const [busy, setBusy] = useState(false)
  const [undoAvailable, setUndoAvailable] = useState(false)
  const [action, setAction] = useState<Action>(null)
  /** File backup yang sudah dipilih & lolos cek header (sebelum password). */
  const [picked, setPicked] = useState<{ path: string; fileName: string } | null>(null)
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

  const openAction = (next: Exclude<Action, null>): void => {
    setNote(null)
    setPassword('')
    setConfirmPass('')
    setPicked(null)
    setAction(next)
  }

  const closeAction = (): void => {
    if (busy) return
    setAction(null)
    setPassword('')
    setConfirmPass('')
    setPicked(null)
  }

  const pickRestoreFile = async (): Promise<void> => {
    setNote(null)
    setPassword('')
    try {
      const res = await window.muse.backupPickRestoreFile()
      if (res.ok) {
        setPicked({ path: res.path, fileName: res.fileName })
        setAction('restore')
      } else if (res.reason !== 'canceled') {
        setNote({ kind: 'err', text: res.reason })
      }
    } catch (err) {
      setNote({ kind: 'err', text: String(err) })
    }
  }

  const runCreate = async (): Promise<void> => {
    // Same rule as the Rust side (`chars().count()`): count code points, not
    // UTF-16 units, so an emoji counts as one character in both places.
    if ([...password].length < MIN_PASSWORD) {
      setNote({ kind: 'err', text: t.backupPasswordShort })
      return
    }
    if (password !== confirmPass) {
      setNote({ kind: 'err', text: t.backupPasswordMismatch })
      return
    }
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupCreate(password)
      if (res.ok) {
        const s = res.summary
        setAction(null)
        setPassword('')
        setConfirmPass('')
        setNote({
          kind: 'ok',
          text: s ? t.backupCreated(s.accounts, s.proxies, s.profiles, res.path ?? '') : t.backupCanceled
        })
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

  const runRestore = async (): Promise<void> => {
    if (!picked) return
    if ([...password].length === 0) {
      setNote({ kind: 'err', text: t.backupPasswordShort })
      return
    }
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupRestore(picked.path, password)
      if (res.ok) {
        const s = res.summary
        setAction(null)
        setPassword('')
        setPicked(null)
        setNote({
          kind: 'ok',
          text: s ? t.backupRestored(s.accounts, s.proxies, s.profiles) : t.backupUndone
        })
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

  const runUndo = async (): Promise<void> => {
    setBusy(true)
    setNote(null)
    try {
      const res = await window.muse.backupUndo()
      if (res.ok) {
        setAction(null)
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

  const runAction = async (): Promise<void> => {
    if (action === 'create') await runCreate()
    else if (action === 'restore') await runRestore()
    else if (action === 'undo') await runUndo()
  }

  const actionTitle =
    action === 'create'
      ? t.backupCreateTitle
      : action === 'restore'
        ? t.backupRestoreTitle
        : t.backupConfirmTitle

  const actionMessage =
    action === 'create'
      ? t.backupConfirmCreate
      : action === 'restore'
        ? `${t.backupConfirmRestore} ${t.backupNoteRestore}`
        : t.backupConfirmUndo

  const actionLabel =
    action === 'create' ? t.backupCreate : action === 'restore' ? t.backupRestore : t.backupUndo

  return (
    <div className="settings-section backup-section">
      <div className="settings-section-title">{t.backupTitle}</div>
      <div className="backup-desc">{t.backupDesc}</div>

      {action ? (
        <div className="backup-form" role="group" aria-label={actionTitle}>
          <div className="backup-form-title">{actionTitle}</div>
          <div className="backup-form-message">{actionMessage}</div>

          {action === 'create' ? (
            <>
              <label className="backup-field">
                <span className="backup-label">{t.backupPassword}</span>
                <input
                  type="password"
                  value={password}
                  placeholder={t.backupPasswordPlaceholder}
                  autoComplete="new-password"
                  autoFocus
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
            </>
          ) : null}

          {action === 'restore' ? (
            <>
              {picked ? (
                <div className="backup-picked">
                  <span className="backup-picked-name" title={picked.path}>
                    {t.backupPickedFile(picked.fileName)}
                  </span>
                  <button
                    type="button"
                    className="backup-pick-another"
                    disabled={busy}
                    onClick={() => void pickRestoreFile()}
                  >
                    {t.backupPickAnother}
                  </button>
                </div>
              ) : null}
              <label className="backup-field">
                <span className="backup-label">{t.backupPasswordRestore}</span>
                <input
                  type="password"
                  value={password}
                  autoComplete="off"
                  autoFocus
                  onChange={(e) => setPassword(e.target.value)}
                  disabled={busy}
                />
              </label>
            </>
          ) : null}

          <div className="backup-form-actions">
            <button
              type="button"
              className="modal-btn ghost"
              disabled={busy}
              onClick={closeAction}
            >
              {t.cancel}
            </button>
            <button
              type="button"
              className={`modal-btn ${action === 'undo' ? 'danger' : 'primary'}`}
              disabled={busy}
              onClick={() => void runAction()}
            >
              {actionLabel}
            </button>
          </div>
        </div>
      ) : (
        <div className="backup-actions">
          <button
            type="button"
            className="pool-import-toggle"
            disabled={busy}
            onClick={() => openAction('create')}
          >
            {t.backupCreate}
          </button>
          <button
            type="button"
            className="pool-import-toggle"
            disabled={busy}
            title={t.backupNoteRestore}
            onClick={() => void pickRestoreFile()}
          >
            {t.backupRestore}
          </button>
          <button
            type="button"
            className="pool-import-toggle"
            disabled={busy || !undoAvailable}
            title={t.backupNoteUndo}
            onClick={() => openAction('undo')}
          >
            {t.backupUndo}
          </button>
        </div>
      )}

      {note ? (
        <div className={`vps-note ${note.kind}`} role="status">
          {note.text}
        </div>
      ) : null}
    </div>
  )
}
