import { useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { Account } from '../types'
import { avatarColorHex, avatarImage, initialOf } from '../avatar'
import { useI18n } from '../I18nContext'
import { setQuotaGroups, useQuotaGroups, type QuotaGroup } from '../quotaGroups'
import { LOGO_LOCKUP } from '../logo'

// MuseRoom 0.4.0 "Satu Fokus": dock akun melayang di kolom kiri sempit,
// topbar ramping (Menu, nama akun, chip status, Tidurkan/Bangunkan, pill
// kuota), drawer menu dan popover kuota. Panel lama tetap dipakai ulang.

interface MeterEntry {
  label: string
  todayUp: number
  todayDown: number
  cycleUp: number
  cycleDown: number
}

function fmt(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

export type FocusPanel = 'slot' | 'monitor' | 'skill' | 'vps' | 'pool' | 'mcp' | null

type RailProps = {
  accounts: Account[]
  activeId: string | null
  onShow: (id: string) => void
  onAdd: () => void
}

export function FocusRail({ accounts, activeId, onShow, onAdd }: RailProps): JSX.Element {
  const { t } = useI18n()
  const ready = accounts.filter((a) => a.siap)
  return (
    <nav className="focus-rail" aria-label={t.navDashboard}>
      <div className="focus-dock">
        {ready.map((a) => {
          const img = avatarImage(a)
          const status = a.asleep ? 'tidur' : a.loggedIn ? 'bangun' : 'belum login'
          return (
            <button
              key={a.id}
              type="button"
              className={`focus-account ${a.id === activeId ? 'active' : ''} ${a.asleep ? 'asleep' : ''}`}
              title={`${a.label} — ${status}`}
              aria-label={`Pindah ke akun ${a.label}, ${status}`}
              aria-current={a.id === activeId ? 'page' : undefined}
              onClick={() => onShow(a.id)}
            >
              {img ? (
                <img src={img} alt="" />
              ) : (
                <span className="focus-initial" style={{ background: avatarColorHex(a.avatarColor) }}>
                  {initialOf(a.label)}
                </span>
              )}
              <span className={`focus-dot ${a.asleep ? 'sleep' : a.loggedIn ? 'on' : 'off'}`} />
              {a.unread > 0 ? <span className="focus-unread">{a.unread > 99 ? '99+' : a.unread}</span> : null}
            </button>
          )
        })}
        <button type="button" className="focus-account focus-add" title={t.addAccount} aria-label={t.addAccount} onClick={onAdd}>
          +
        </button>
      </div>
    </nav>
  )
}

type TopBarProps = {
  dockHidden: boolean
  onToggleDock: () => void
  account: Account | null
  activePanel: FocusPanel
  vpsOnline: boolean
  vpsRequired: boolean
  split: boolean
  canSplit: boolean
  onToggleSplit: () => void
  onToggleSleep: (id: string) => void
  onOpenPanel: (panel: Exclude<FocusPanel, null>) => void
  onOpenSettings: () => void
  onOpenBackup: () => void
  /** Drawer/popover terbuka: native webview harus diparkir agar tidak menutupi. */
  onOverlay: (open: boolean) => void
}

export function FocusTopBar(p: TopBarProps): JSX.Element {
  const { t } = useI18n()
  const [menuOpen, setMenuOpen] = useState(false)
  const [version, setVersion] = useState('')
  useEffect(() => { window.muse.getVersion().then((v) => { if (v) setVersion(v) }).catch(() => undefined) }, [])
  const [quotaOpen, setQuotaOpen] = useState(false)
  const groups = useQuotaGroups()
  const [meter, setMeter] = useState<MeterEntry[]>([])
  const menuRef = useRef<HTMLDivElement>(null)
  const quotaRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const load = (): void => {
      invoke<QuotaGroup[]>('quota_groups').then(setQuotaGroups).catch(() => undefined)
      invoke<MeterEntry[]>('quota_meter').then(setMeter).catch(() => undefined)
    }
    load()
    const timer = window.setInterval(load, 60000)
    return () => window.clearInterval(timer)
  }, [])

  useEffect(() => { p.onOverlay(menuOpen || quotaOpen) }, [menuOpen, quotaOpen])

  useEffect(() => {
    if (!menuOpen && !quotaOpen) return
    const onDown = (e: MouseEvent): void => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) setMenuOpen(false)
      if (quotaRef.current && !quotaRef.current.contains(e.target as Node)) setQuotaOpen(false)
    }
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') {
        setMenuOpen(false)
        setQuotaOpen(false)
      }
    }
    window.addEventListener('mousedown', onDown)
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('mousedown', onDown)
      window.removeEventListener('keydown', onKey)
    }
  }, [menuOpen, quotaOpen])

  const group = groups.find((g) => g.officialOk && g.quotaBytes > 0) ?? groups[0] ?? null
  const readable = !!group && group.officialOk && group.quotaBytes > 0
  const remaining = readable ? Math.max(0, group.quotaBytes - group.usedBytes) : 0
  const pct = readable ? Math.min(100, (group.usedBytes / group.quotaBytes) * 100) : 0
  const localToday = meter.reduce((s, e) => s + e.todayUp + e.todayDown, 0)
  const localCycle = meter.reduce((s, e) => s + e.cycleUp + e.cycleDown, 0)
  const acc = p.account

  const menuItem = (panel: Exclude<FocusPanel, null>, label: string): JSX.Element => (
    <button
      type="button"
      role="menuitem"
      className={`focus-menu-item ${p.activePanel === panel ? 'active' : ''}`}
      onClick={() => {
        setMenuOpen(false)
        p.onOpenPanel(panel)
      }}
    >
      {label}
    </button>
  )

  return (
    <div className="focus-topbar">
      <button
        type="button"
        className="focus-icon-btn"
        title={`${p.dockHidden ? t.showSidebar : t.hideSidebar} (Ctrl+B)`}
        aria-label={p.dockHidden ? t.showSidebar : t.hideSidebar}
        aria-pressed={!p.dockHidden}
        onClick={p.onToggleDock}
      >
        ◧
      </button>
      <div className="focus-menu-wrap" ref={menuRef}>
        <button
          id="focus-menu-btn"
          type="button"
          className="focus-btn"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          onClick={() => {
            setQuotaOpen(false)
            setMenuOpen((v) => !v)
          }}
        >
          Menu
        </button>
        {menuOpen && (
          <nav className="focus-drawer" role="menu">
            {menuItem('slot', t.navDashboard)}
            {menuItem('monitor', t.monitorTitle)}
            {menuItem('skill', t.skillTitle)}
            {menuItem('vps', t.vpsTitle)}
            {menuItem('pool', t.proxyPool)}
            {menuItem('mcp', t.mcpTitle)}
            <div className="focus-menu-sep" />
            <button type="button" role="menuitem" className="focus-menu-item" onClick={() => { setMenuOpen(false); p.onOpenSettings() }}>
              {t.settings}
            </button>
            <button type="button" role="menuitem" className="focus-menu-item" onClick={() => { setMenuOpen(false); p.onOpenBackup() }}>
              {t.backupTitle}
            </button>
          </nav>
        )}
      </div>
      <span className="focus-brand" title={version ? `MuseRoom versi ${version}` : 'MuseRoom'}>
        <img src={LOGO_LOCKUP} alt="MuseRoom" />
        {version ? <small>v{version}</small> : null}
      </span>

      {acc ? (
        <>
          <span className="focus-account-name">{acc.label}</span>
          <span className="focus-status-chip">
            <span className={`focus-dot inline ${acc.asleep ? 'sleep' : acc.loggedIn ? 'on' : 'off'}`} />
            {acc.asleep ? 'Tidur' : acc.loggedIn ? 'Bangun' : 'Belum login'}
          </span>
        </>
      ) : (
        <span className="focus-account-name">MuseRoom</span>
      )}

      <span className="focus-spacer" />

      <button type="button" className="focus-btn quiet focus-home-btn" title="Kembali ke Muse (halaman utama)" onClick={() => window.muse.loadUrl('https://muse.ai')}>Kembali ke Muse</button>
      <button type="button" className="focus-icon-btn" title={t.back} aria-label={t.back} onClick={() => window.muse.goBack()}>‹</button>
      <button type="button" className="focus-icon-btn" title={t.forward} aria-label={t.forward} onClick={() => window.muse.goForward()}>›</button>
      <button type="button" className="focus-icon-btn" title={t.reload} aria-label={t.reload} onClick={() => window.muse.reload()}>⟳</button>
      <button
        type="button"
        className={`focus-icon-btn ${p.split ? 'on' : ''}`}
        title={p.split ? t.unsplitView : t.splitView}
        aria-pressed={p.split}
        disabled={!p.canSplit}
        onClick={p.onToggleSplit}
      >
        ◫
      </button>
      {p.vpsOnline || p.vpsRequired ? (
        <button type="button" className="focus-btn quiet" title={p.vpsOnline ? t.vpsOnline : t.vpsRequired} onClick={() => p.onOpenPanel('vps')}>
          <span className={`focus-dot inline ${p.vpsOnline ? 'on' : 'sleep'}`} /> VPS
        </button>
      ) : null}
      <button type="button" className="focus-btn quiet focus-site-btn" title={t.toggleSite} onClick={() => window.muse.toggleSite()}>
        muse.ai ⇄ meta.ai
      </button>
      {acc ? (
        <button type="button" className="focus-btn quiet focus-sleep-btn" onClick={() => p.onToggleSleep(acc.id)}>
          {acc.asleep ? 'Bangunkan' : 'Tidurkan'}
        </button>
      ) : null}

      <div className="focus-quota-wrap" ref={quotaRef}>
        <button
          type="button"
          className="focus-quota-pill"
          aria-expanded={quotaOpen}
          onClick={() => {
            setMenuOpen(false)
            setQuotaOpen((v) => !v)
          }}
        >
          {group ? (
            readable ? (
              <>{group.name} sisa <b>{fmt(remaining)}</b></>
            ) : (
              <>{group.name} <b>belum terbaca</b></>
            )
          ) : (
            <>Proxy <b>belum ada</b></>
          )}
        </button>
        {quotaOpen && (
          <div className="focus-quota-pop">
            <div className="focus-quota-head">
              <strong>{group ? group.name : 'Monitoring'}</strong>
              <button type="button" className="focus-btn quiet small" onClick={() => setQuotaOpen(false)}>Tutup</button>
            </div>
            {readable && group ? (
              <>
                <div className="focus-quota-big">{fmt(remaining)} <span>sisa resmi</span></div>
                <div className="focus-quota-bar"><span style={{ width: `${pct}%` }} /></div>
                <div className="focus-kv"><span>Resmi terpakai</span><b>{fmt(group.usedBytes)} dari {fmt(group.quotaBytes)}</b></div>
              </>
            ) : (
              <div className="focus-quota-big">— <span>resmi belum terbaca</span></div>
            )}
            <div className="focus-kv"><span>Lokal siklus ini</span><b>{fmt(localCycle)}</b></div>
            <div className="focus-kv"><span>Lokal hari ini</span><b>{fmt(localToday)}</b></div>
            {group?.periodEnd ? (
              <div className="focus-kv"><span>Reset</span><b>{group.periodEnd.slice(0, 10)}</b></div>
            ) : null}
            <button
              type="button"
              className="focus-btn primary focus-quota-open"
              onClick={() => {
                setQuotaOpen(false)
                p.onOpenPanel('pool')
              }}
            >
              Buka Proxy
            </button>
          </div>
        )}
      </div>
    </div>
  )
}
