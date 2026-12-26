import { useEffect } from 'react'
import { useI18n } from '../I18nContext'
import { BackupSection } from './BackupSection'

type Props = {
  onClose: () => void
  /** Called after a restore/undo succeeds so the rest of the app refreshes. */
  onRestored: () => void
}

/** Popup "Backup & restore" (opened from the hamburger menu, like Settings). */
export function BackupModal({ onClose, onRestored }: Props): JSX.Element {
  const { t } = useI18n()

  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  return (
    <div
      className="modal-overlay content-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div className="modal settings-modal backup-modal" role="dialog" aria-modal="true" aria-labelledby="backup-modal-title">
        <div className="settings-head">
          <div className="modal-title" id="backup-modal-title">{t.backupTitle}</div>
          <button
            type="button"
            className="modal-close"
            title={t.close}
            aria-label={t.close}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <div className="settings-body">
          <BackupSection onRestored={onRestored} />
        </div>

        <div className="modal-actions">
          <button type="button" className="modal-btn primary" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  )
}
