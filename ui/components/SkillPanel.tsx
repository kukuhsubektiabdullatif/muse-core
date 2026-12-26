import { useEffect, useRef, useState } from 'react'
import { useI18n } from '../I18nContext'
import type { SkillGroup } from '../i18n'
import type { Account, CustomSkill } from '../types'
import { avatarColorHex, avatarImage, initialOf } from '../avatar'

type Props = {
  onClose: () => void
  accounts: Account[]
  /** Kirim: buka akun (tab Muse) lalu tempel teks ke kotak chat-nya. */
  onSendToAccount: (accountId: string, text: string) => void
}

/** Form state for adding/editing a custom skill (`id` empty = new). */
type SkillDraft = {
  id: string
  name: string
  desc: string
  content: string
}

const EMPTY_DRAFT: SkillDraft = { id: '', name: '', desc: '', content: '' }

/** Writes text to the clipboard; falls back to a hidden textarea if needed. */
async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
    // WebView2 may refuse the async clipboard API; the legacy path still works.
  }
  const area = document.createElement('textarea')
  area.value = text
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.appendChild(area)
  area.select()
  const ok = document.execCommand('copy')
  area.remove()
  if (!ok) throw new Error('copy failed')
}

/** Skill links for one item; the group's core skill always rides along. */
function linksFor(group: SkillGroup, itemId: string): string[] {
  const ids =
    group.coreId && group.coreId !== itemId ? [group.coreId, itemId] : [itemId]
  return ids.map((id) => `${group.baseUrl}${id}/SKILL.md`)
}

/**
 * Tab "Skill Library" — katalog prompt siap tempel untuk chat Muse. Katalog
 * bawaan ada di i18n; skill buatan pengguna disimpan di `settings.json`
 * (`customSkills`) lewat settings_get/settings_set.
 */
export function SkillPanel({ onClose, accounts, onSendToAccount }: Props): JSX.Element {
  const { t } = useI18n()
  const [note, setNote] = useState<{ kind: 'ok' | 'err'; text: string } | null>(null)
  const timer = useRef<number | null>(null)
  const [mine, setMine] = useState<CustomSkill[]>([])
  const [draft, setDraft] = useState<SkillDraft | null>(null)
  const [saving, setSaving] = useState(false)
  const [search, setSearch] = useState('')
  /** Popup pilih akun: teks skill yang akan ditempel ke chat akun terpilih. */
  const [sendText, setSendText] = useState<string | null>(null)
  const [accountSearch, setAccountSearch] = useState('')
  const accountSearchRef = useRef<HTMLInputElement>(null)

  // Popup kirim: fokus ke kotak cari akun, Esc menutup.
  useEffect(() => {
    if (sendText == null) return
    setAccountSearch('')
    const focusTimer = window.setTimeout(() => accountSearchRef.current?.focus(), 30)
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') setSendText(null)
    }
    window.addEventListener('keydown', onKey)
    return () => {
      window.clearTimeout(focusTimer)
      window.removeEventListener('keydown', onKey)
    }
  }, [sendText])

  useEffect(() => {
    window.muse
      .getSettings()
      .then((s) => setMine(s.customSkills ?? []))
      .catch(() => undefined)
    return () => {
      if (timer.current) window.clearTimeout(timer.current)
    }
  }, [])

  const flash = (kind: 'ok' | 'err', text: string): void => {
    setNote({ kind, text })
    if (timer.current) window.clearTimeout(timer.current)
    timer.current = window.setTimeout(() => setNote(null), 2600)
  }

  const copy = (text: string, okText: string): void => {
    void copyText(text).then(
      () => flash('ok', okText),
      () => flash('err', t.skillCopyFail)
    )
  }

  const submitDraft = async (): Promise<void> => {
    if (!draft) return
    const name = draft.name.trim()
    const desc = draft.desc.trim()
    const content = draft.content.trim()
    if (!name || !content) {
      flash('err', t.skillRequired)
      return
    }
    const item: CustomSkill = {
      id: draft.id || `s-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
      name,
      desc,
      content
    }
    const exists = mine.some((s) => s.id === item.id)
    const next = exists ? mine.map((s) => (s.id === item.id ? item : s)) : [...mine, item]
    setSaving(true)
    try {
      const saved = await window.muse.setSettings({ customSkills: next })
      setMine(saved.customSkills ?? next)
      setDraft(null)
      flash('ok', t.skillSaved(name))
    } catch {
      flash('err', t.skillSaveFail)
    } finally {
      setSaving(false)
    }
  }

  const importSkills = async (): Promise<void> => {
    setSaving(true)
    try {
      const res = await window.muse.importSkillsJson()
      if (!res.ok) {
        if (res.reason === 'too-large') flash('err', t.importTooLarge)
        else if (res.reason !== 'canceled') flash('err', t.skillImportFail)
        return
      }
      const saved = await window.muse.getSettings()
      setMine(saved.customSkills ?? [])
      flash('ok', t.skillImported(res.added))
    } catch {
      flash('err', t.skillImportFail)
    } finally {
      setSaving(false)
    }
  }

  const exportSkills = async (): Promise<void> => {
    setSaving(true)
    try {
      const res = await window.muse.exportSkillsJson()
      if (!res.ok) {
        if (res.reason !== 'canceled') flash('err', t.skillSaveFail)
        return
      }
      flash('ok', t.skillExported(res.count, res.path))
    } catch {
      flash('err', t.skillSaveFail)
    } finally {
      setSaving(false)
    }
  }

  const removeMine = async (skill: CustomSkill): Promise<void> => {
    const next = mine.filter((s) => s.id !== skill.id)
    setSaving(true)
    try {
      const saved = await window.muse.setSettings({ customSkills: next })
      setMine(saved.customSkills ?? next)
      if (draft?.id === skill.id) setDraft(null)
      flash('ok', t.skillDeleted(skill.name))
    } catch {
      flash('err', t.skillSaveFail)
    } finally {
      setSaving(false)
    }
  }

  const q = search.trim().toLowerCase()
  const hit = (...texts: string[]): boolean => texts.some((text) => text.toLowerCase().includes(q))
  const mineFiltered = q ? mine.filter((s) => hit(s.name, s.desc, s.content)) : mine
  const groupsFiltered = t.skillGroups
    .map((group) => ({
      ...group,
      items: q ? group.items.filter((item) => hit(item.name, item.desc, group.title)) : group.items
    }))
    .filter((group) => group.items.length > 0)
  const toolsFiltered = q ? t.skillTools.filter((tool) => hit(tool.name, tool.desc)) : t.skillTools
  const nothingFound = !!q && mineFiltered.length === 0 && groupsFiltered.length === 0 && toolsFiltered.length === 0

  const aq = accountSearch.trim().toLowerCase()
  const accountsFiltered = accounts.filter(
    (a) =>
      !aq ||
      a.label.toLowerCase().includes(aq) ||
      a.id.toLowerCase().includes(aq) ||
      (a.email ?? '').toLowerCase().includes(aq)
  )
  /** Alasan akun belum bisa dikirimi skill (null = siap). */
  const accountBlocked = (a: Account): string | null =>
    a.asleep ? t.skillSendDisabledAsleep : !a.loggedIn ? t.skillSendDisabledNotLoggedIn : null
  const pickAccount = (a: Account): void => {
    if (!sendText || accountBlocked(a)) return
    const text = sendText
    setSendText(null)
    onSendToAccount(a.id, text)
  }

  return (
    <section className="proxy-pool-panel skill-panel" aria-label={t.skillTitle}>
      <header className="proxy-pool-header">
        <span className="proxy-pool-title">{t.skillTitle}</span>
        <div className="proxy-pool-head-actions">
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

      {note ? (
        <div className={`vps-panel-note ${note.kind}`} role="status">
          <span>{note.text}</span>
        </div>
      ) : null}

      <div className="skill-body">
        <h1 className="skill-heading">{t.skillHeading}</h1>
        <p className="skill-intro">{t.skillIntro}</p>

        <ol className="skill-steps">
          {t.skillSteps.map((step, i) => (
            <li key={i}>{step}</li>
          ))}
          <li className="skill-note">{t.skillNote}</li>
        </ol>

        <div className="skill-search-row">
          <input
            type="search"
            className="pool-search skill-search"
            placeholder={t.skillSearchPlaceholder}
            aria-label={t.skillSearchPlaceholder}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>

        {nothingFound ? <p className="skill-about">{t.skillSearchEmpty}</p> : null}

        <section className="skill-section" aria-label={t.skillMineTitle}>
          <div className="skill-section-head">
            <h2 className="skill-section-title">{t.skillMineTitle}</h2>
            <span className="skill-count">{mine.length}</span>
            <div className="skill-head-actions">
              <button
                type="button"
                className="pool-import-toggle"
                title={t.skillImportHint}
                aria-label={t.skillImport}
                disabled={saving}
                onClick={() => void importSkills()}
              >
                {t.skillImport}
              </button>
              <button
                type="button"
                className="pool-import-toggle"
                title={t.skillExportHint}
                aria-label={t.skillExport}
                disabled={saving || mine.length === 0}
                onClick={() => void exportSkills()}
              >
                {t.skillExport}
              </button>
              <button
                type="button"
                className="pool-probe-all skill-add-btn"
                aria-label={t.skillAdd}
                disabled={saving}
                onClick={() => setDraft(EMPTY_DRAFT)}
              >
                {t.skillAdd}
              </button>
            </div>
          </div>

          {draft ? (
            <div className="skill-card skill-form">
              <div className="skill-form-title">
                {draft.id ? t.skillEditTitle : t.skillNewTitle}
              </div>
              <label className="modal-field-label" htmlFor="skill-name-input">
                {t.skillName}
              </label>
              <input
                id="skill-name-input"
                className="skill-input"
                type="text"
                spellCheck={false}
                value={draft.name}
                placeholder={t.skillNamePlaceholder}
                onChange={(e) => setDraft({ ...draft, name: e.target.value })}
              />
              <label className="modal-field-label" htmlFor="skill-desc-input">
                {t.skillDescLabel}
              </label>
              <input
                id="skill-desc-input"
                className="skill-input"
                type="text"
                value={draft.desc}
                placeholder={t.skillDescPlaceholder}
                onChange={(e) => setDraft({ ...draft, desc: e.target.value })}
              />
              <label className="modal-field-label" htmlFor="skill-content-input">
                {t.skillContentLabel}
              </label>
              <textarea
                id="skill-content-input"
                className="skill-input skill-textarea"
                rows={6}
                spellCheck={false}
                value={draft.content}
                placeholder={t.skillContentPlaceholder}
                onChange={(e) => setDraft({ ...draft, content: e.target.value })}
              />
              <div className="modal-actions">
                <button
                  type="button"
                  className="modal-btn ghost"
                  disabled={saving}
                  onClick={() => setDraft(null)}
                >
                  {t.cancel}
                </button>
                <button
                  type="button"
                  className="modal-btn primary"
                  disabled={saving}
                  onClick={() => void submitDraft()}
                >
                  {t.skillSave}
                </button>
              </div>
            </div>
          ) : null}

          {mine.length === 0 && !draft ? (
            <p className="skill-about skill-mine-empty">{t.skillMineEmpty}</p>
          ) : null}

          {mineFiltered.length > 0 ? (
            <div className="skill-card">
              {mineFiltered.map((skill) => (
                <div key={skill.id} className="skill-row">
                  <div className="skill-row-text">
                    <strong>{skill.name}</strong>
                    {skill.desc ? <small>{skill.desc}</small> : null}
                  </div>
                  <div className="skill-row-actions">
                    <button
                      type="button"
                      className="pool-import-toggle"
                      aria-label={`${t.skillCopy} ${skill.name}`}
                      onClick={() => copy(skill.content, t.skillCopied(skill.name))}
                    >
                      {t.skillCopy}
                    </button>
                    <button
                      type="button"
                      className="pool-import-toggle"
                      aria-label={`${t.skillSend} ${skill.name}`}
                      onClick={() => setSendText(skill.content)}
                    >
                      {t.skillSend}
                    </button>
                    <button
                      type="button"
                      className="pool-import-toggle"
                      aria-label={`${t.skillEdit} ${skill.name}`}
                      disabled={saving}
                      onClick={() =>
                        setDraft({
                          id: skill.id,
                          name: skill.name,
                          desc: skill.desc,
                          content: skill.content
                        })
                      }
                    >
                      {t.skillEdit}
                    </button>
                    <button
                      type="button"
                      className="pool-import-toggle skill-delete-btn"
                      aria-label={`${t.skillDelete} ${skill.name}`}
                      disabled={saving}
                      onClick={() => void removeMine(skill)}
                    >
                      {t.skillDelete}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          ) : null}
        </section>

        {groupsFiltered.map((group) => (
          <section key={group.id} className="skill-section" aria-label={group.title}>
            <div className="skill-section-head">
              <h2 className="skill-section-title">{group.title}</h2>
              <span className="skill-count">{group.items.length}</span>
            </div>
            <p className="skill-about">{group.about}</p>

            <div className="skill-card">
              <div className="skill-row">
                <div className="skill-row-text">
                  <strong>{t.skillAllTitle(group.title)}</strong>
                  <small>{t.skillAllHint(group.items.length)}</small>
                </div>
                <div className="skill-row-actions">
                  <button
                    type="button"
                    className="pool-probe-all"
                    aria-label={t.skillAllTitle(group.title)}
                    onClick={() => {
                      const links = [...new Set(group.items.flatMap((item) => linksFor(group, item.id)))]
                      copy(t.skillPrompt(links), t.skillCopiedAll(group.title))
                    }}
                  >
                    {t.skillCopyAll}
                  </button>
                  <button
                    type="button"
                    className="pool-import-toggle"
                    aria-label={t.skillSendAll}
                    onClick={() => {
                      const links = [...new Set(group.items.flatMap((item) => linksFor(group, item.id)))]
                      setSendText(t.skillPrompt(links))
                    }}
                  >
                    {t.skillSendAll}
                  </button>
                </div>
              </div>

              {group.items.map((item) => (
                <div key={item.id} className="skill-row">
                  <div className="skill-row-text">
                    <strong>{item.name}</strong>
                    <small>{item.desc}</small>
                  </div>
                  <div className="skill-row-actions">
                    <button
                      type="button"
                      className="pool-import-toggle"
                      aria-label={`${t.skillCopy} ${item.name}`}
                      onClick={() => copy(t.skillPrompt(linksFor(group, item.id)), t.skillCopied(item.name))}
                    >
                      {t.skillCopy}
                    </button>
                    <button
                      type="button"
                      className="pool-import-toggle"
                      aria-label={`${t.skillSend} ${item.name}`}
                      onClick={() => setSendText(t.skillPrompt(linksFor(group, item.id)))}
                    >
                      {t.skillSend}
                    </button>
                  </div>
                </div>
              ))}
            </div>
            <div className="skill-by">{group.by}</div>
          </section>
        ))}

        {toolsFiltered.length > 0 ? (
        <section className="skill-section" aria-label={t.skillToolsTitle}>
          <div className="skill-section-head">
            <h2 className="skill-section-title">{t.skillToolsTitle}</h2>
          </div>
          <p className="skill-about">{t.skillToolsAbout}</p>
          <div className="skill-card">
            {toolsFiltered.map((tool) => (
              <div key={tool.name} className="skill-row">
                <div className="skill-row-text">
                  <strong>{tool.name}</strong>
                  <small>{tool.desc}</small>
                </div>
                <button
                  type="button"
                  className="pool-import-toggle"
                  aria-label={`${t.skillCopyLink} ${tool.name}`}
                  onClick={() => copy(tool.url, t.skillLinkCopied(tool.name))}
                >
                  {t.skillCopyLink}
                </button>
              </div>
            ))}
          </div>
        </section>
        ) : null}
      </div>

      {sendText != null ? (
        <div
          className="modal-overlay content-overlay"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setSendText(null)
          }}
        >
          <div className="modal skill-send-modal" role="dialog" aria-modal="true" aria-label={t.skillSendPickTitle}>
            <div className="modal-head">
              <div className="modal-title">{t.skillSendPickTitle}</div>
              <button
                type="button"
                className="modal-close"
                title={t.close}
                aria-label={t.close}
                onClick={() => setSendText(null)}
              >
                ✕
              </button>
            </div>

            <div className="skill-send-search-wrap">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" aria-hidden="true">
                <circle cx="11" cy="11" r="6.5" stroke="currentColor" strokeWidth="1.8" />
                <path d="M16 16l4.5 4.5" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
              </svg>
              <input
                ref={accountSearchRef}
                type="search"
                className="skill-send-search"
                placeholder={t.skillSendSearch}
                aria-label={t.skillSendSearch}
                value={accountSearch}
                onChange={(e) => setAccountSearch(e.target.value)}
              />
            </div>

            <div className="skill-send-list" role="listbox" aria-label={t.skillSendPickTitle}>
              {accounts.length === 0 ? (
                <div className="skill-send-empty">{t.skillSendEmpty}</div>
              ) : accountsFiltered.length === 0 ? (
                <div className="skill-send-empty">{t.skillSendNoMatch}</div>
              ) : (
                accountsFiltered.map((account) => {
                  const blocked = accountBlocked(account)
                  const image = avatarImage(account)
                  return (
                    <button
                      key={account.id}
                      type="button"
                      role="option"
                      aria-selected={false}
                      className={`skill-send-account ${blocked ? 'disabled' : ''}`}
                      title={blocked ?? account.label}
                      disabled={!!blocked}
                      onClick={() => pickAccount(account)}
                    >
                      <span
                        className="slot-avatar sm"
                        style={{ background: avatarColorHex(account.avatarColor) }}
                      >
                        {image ? <img src={image} alt={account.label} /> : <span>{initialOf(account.label)}</span>}
                      </span>
                      <span className="skill-send-account-text">
                        <strong>{account.label}</strong>
                        {account.email ? <small>{account.email}</small> : null}
                      </span>
                      {blocked ? <span className="skill-send-reason">{blocked}</span> : null}
                    </button>
                  )
                })
              )}
            </div>
          </div>
        </div>
      ) : null}
    </section>
  )
}
