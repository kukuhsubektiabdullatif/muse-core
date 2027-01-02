import { useEffect, useState } from 'react'
import type { Account, AppSettings, ThemeMode, VpsState, VpsTunnelStatus } from '../types'
import { applyTheme } from '../theme'
import { useI18n } from '../I18nContext'
import { VpsSettingsSection } from './VpsSettingsSection'
import { GuideModal } from './GuideModal'

type Props = {
  onClose: () => void
  vps: VpsState
  vpsStatuses: Record<string, VpsTunnelStatus>
  accounts: Account[]
  onVps: (next: VpsState) => void
  onStatuses: () => void
}

const THEMES: { value: ThemeMode; key: 'themeDark' | 'themeLight' | 'themeSystem' }[] = [
  { value: 'dark', key: 'themeDark' },
  { value: 'light', key: 'themeLight' },
  { value: 'system', key: 'themeSystem' }
]

const LANGS: { value: AppSettings['language']; key: 'languageId' | 'languageEn' }[] = [
  { value: 'id', key: 'languageId' },
  { value: 'en', key: 'languageEn' }
]

export function SettingsModal({ onClose, vps, vpsStatuses, accounts, onVps, onStatuses }: Props): JSX.Element {
  const { t } = useI18n()
  const [settings, setSettings] = useState<AppSettings>({
    notificationsEnabled: true,
    theme: 'dark',
    sidebarHidden: false,
    language: 'en'
  })
  const [loaded, setLoaded] = useState(false)
  const [version, setVersion] = useState('')
  const [autostart, setAutostart] = useState(false)
  const [guideOpen, setGuideOpen] = useState(false)
  const [updateNote, setUpdateNote] = useState<string | null>(null)
  const [updateUrl, setUpdateUrl] = useState('')
  const [checking, setChecking] = useState(false)

  useEffect(() => {
    window.muse.getSettings().then((s) => {
      setSettings(s)
      setLoaded(true)
    })
    window.muse.getVersion().then(setVersion).catch(() => undefined)
    window.muse.getAutostart().then(setAutostart).catch(() => undefined)
  }, [])

  // Esc closes the dialog (keyboard users expect the same as the close button).
  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  const runCheckUpdate = async (): Promise<void> => {
    setChecking(true)
    setUpdateNote(null)
    setUpdateUrl('')
    try {
      const res = await window.muse.checkUpdate()
      if (!res.ok) setUpdateNote(res.reason ?? t.updateNone)
      else if (!res.latest) setUpdateNote(t.updateNone)
      else if (res.updateAvailable) {
        setUpdateNote(t.updateAvailableText(res.latest))
        setUpdateUrl(res.url ?? '')
      } else setUpdateNote(t.updateLatest(res.current))
    } catch (err) {
      setUpdateNote(String(err))
    } finally {
      setChecking(false)
    }
  }

  const toggleAutostart = async (): Promise<void> => {
    try {
      setAutostart(await window.muse.setAutostart(!autostart))
    } catch (err) {
      console.error('setAutostart failed:', err)
    }
  }

  const toggleNotifications = async (): Promise<void> => {
    const next = !settings.notificationsEnabled
    setSettings((s) => ({ ...s, notificationsEnabled: next }))
    const saved = await window.muse.setSettings({ notificationsEnabled: next })
    setSettings(saved)
  }

  const toggleVpsAutoConnect = async (): Promise<void> => {
    try {
      onVps(await window.muse.setVpsAutoConnect(!vps.autoConnect))
    } catch (err) {
      console.error('setVpsAutoConnect failed:', err)
    }
  }

  const pickTheme = async (theme: ThemeMode): Promise<void> => {
    setSettings((s) => ({ ...s, theme }))
    applyTheme(theme)
    const saved = await window.muse.setSettings({ theme })
    setSettings(saved)
  }

  const pickLanguage = async (language: AppSettings['language']): Promise<void> => {
    setSettings((s) => ({ ...s, language }))
    const saved = await window.muse.setSettings({ language })
    setSettings(saved)
  }

  return (
    <div
      className="modal-overlay content-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div className="modal settings-modal" role="dialog" aria-modal="true" aria-labelledby="settings-modal-title">
        <div className="settings-head">
          <div className="modal-title" id="settings-modal-title">{t.settingsTitle}</div>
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
          <div className="settings-section">
            <div className="settings-section-title">{t.theme}</div>
            <div className="segmented" role="radiogroup" aria-label={t.theme}>
              {THEMES.map((item) => (
                <button
                  key={item.value}
                  type="button"
                  role="radio"
                  aria-checked={settings.theme === item.value}
                  className={settings.theme === item.value ? 'active' : ''}
                  onClick={() => void pickTheme(item.value)}
                  disabled={!loaded}
                >
                  {t[item.key]}
                </button>
              ))}
            </div>
          </div>

          <div className="settings-section">
            <div className="settings-section-title">{t.language}</div>
            <div className="segmented" role="radiogroup" aria-label={t.language}>
              {LANGS.map((item) => (
                <button
                  key={item.value}
                  type="button"
                  role="radio"
                  aria-checked={settings.language === item.value}
                  className={settings.language === item.value ? 'active' : ''}
                  onClick={() => void pickLanguage(item.value)}
                  disabled={!loaded}
                >
                  {t[item.key]}
                </button>
              ))}
            </div>
          </div>

          <label className="settings-row">
            <span className="settings-label">
              {t.notifications}
              <span className="settings-hint">{t.notificationsHint}</span>
            </span>
            <button
              type="button"
              role="switch"
              aria-checked={settings.notificationsEnabled}
              aria-label={t.notifications}
              className={`toggle ${settings.notificationsEnabled ? 'on' : ''}`}
              onClick={() => void toggleNotifications()}
              disabled={!loaded}
            >
              <span className="toggle-knob" />
            </button>
          </label>

          <label className="settings-row">
            <span className="settings-label">
              {t.autostart}
              <span className="settings-hint">{t.autostartHint}</span>
            </span>
            <button
              type="button"
              role="switch"
              aria-checked={autostart}
              aria-label={t.autostart}
              className={`toggle ${autostart ? 'on' : ''}`}
              onClick={() => void toggleAutostart()}
              disabled={!loaded}
            >
              <span className="toggle-knob" />
            </button>
          </label>

          <label className="settings-row">
            <span className="settings-label">
              {t.vpsAutoConnect}
              <span className="settings-hint">{t.vpsAutoConnectHint}</span>
            </span>
            <button
              type="button"
              role="switch"
              aria-checked={vps.autoConnect}
              aria-label={t.vpsAutoConnect}
              className={`toggle ${vps.autoConnect ? 'on' : ''}`}
              onClick={() => void toggleVpsAutoConnect()}
              disabled={!loaded}
            >
              <span className="toggle-knob" />
            </button>
          </label>

          <VpsSettingsSection
            vps={vps}
            statuses={vpsStatuses}
            accounts={accounts}
            onVps={onVps}
            onStatuses={onStatuses}
          />

          <div className="settings-section about-section">
            <div className="settings-section-title">{t.about}</div>
            <div className="about-name">
              MuseRoom <span className="about-version">v{version || '-'}</span>
            </div>
            <div className="about-desc">{t.aboutDesc}</div>
            <div className="backup-actions">
              <button type="button" className="pool-import-toggle" onClick={() => setGuideOpen(true)}>
                {t.guideOpen}
              </button>
              <button
                type="button"
                className="pool-import-toggle"
                disabled={checking}
                onClick={() => void runCheckUpdate()}
              >
                {checking ? t.updateChecking : t.updateCheck}
              </button>
            </div>
            {updateNote ? (
              <div className="vps-note ok" role="status">
                {updateNote}
                {updateUrl ? (
                  <>
                    {' '}
                    <button
                      type="button"
                      className="about-link"
                      onClick={() => void window.muse.openExternal(updateUrl)}
                    >
                      {t.updateOpen} ↗
                    </button>
                  </>
                ) : null}
              </div>
            ) : null}
            <button
              type="button"
              className="about-link"
              onClick={() => void window.muse.openExternal('https://github.com/kukuhsubektiabdullatif/muse-core')}
            >
              {t.aboutRepo} ↗
            </button>
          </div>
        </div>

        <div className="modal-actions">
          <button type="button" className="modal-btn primary" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
      {guideOpen ? <GuideModal onClose={() => setGuideOpen(false)} /> : null}
    </div>
  )
}
