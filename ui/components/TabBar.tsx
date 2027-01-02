import { useEffect, useRef, useState } from 'react'
import type { AppTab, ViewVpsRoute } from '../types'
import { useI18n } from '../I18nContext'
import { ContextMenu, type MenuEntry } from './ContextMenu'
import { ProxyChip } from './ProxyChip'
import { avatarColorHex, initialOf } from '../avatar'

type Props = {
  tabs: AppTab[]
  onActivate: (id: string) => void
  onClose: (id: string) => void
  onNew: () => void
  onReorder: (id: string, toIndex: number) => void
  /** Change the connection of the account behind this tab. */
  onChangeIp: (accountId: string) => void
  /** Account ids that are on a pool entry (not the direct connection). */
  proxied: Set<string>
  /** Per-account online VPS route (online profile bound to that account). */
  vpsRouteFor: (accountId: string) => ViewVpsRoute | null
}

function initial(label: string): string {
  return initialOf(label)
}

export function TabBar({
  tabs,
  onActivate,
  onClose,
  onNew,
  onReorder,
  onChangeIp,
  proxied,
  vpsRouteFor
}: Props): JSX.Element {
  const { t } = useI18n()
  const stripRef = useRef<HTMLDivElement>(null)
  const [dragId, setDragId] = useState<string | null>(null)
  const [overIndex, setOverIndex] = useState<number | null>(null)
  const [menu, setMenu] = useState<{ x: number; y: number; items: MenuEntry[] } | null>(null)
  // Strip akun gulir (Android parity): arrows only scroll, never switch.
  const [canLeft, setCanLeft] = useState(false)
  const [canRight, setCanRight] = useState(false)
  const updateArrows = (): void => {
    const el = stripRef.current
    if (!el) return
    setCanLeft(el.scrollLeft > 4)
    setCanRight(el.scrollLeft + el.clientWidth < el.scrollWidth - 4)
  }
  useEffect(() => {
    updateArrows()
    window.addEventListener('resize', updateArrows)
    return () => window.removeEventListener('resize', updateArrows)
  }, [tabs])

  // Keep the active tab visible when it changes or the strip overflows.
  useEffect(() => {
    const active = tabs.find((tab) => tab.active)
    const el = stripRef.current?.querySelector<HTMLElement>(`[data-tab-id="${active?.id}"]`)
    el?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }, [tabs])

  const endDrag = (): void => {
    setDragId(null)
    setOverIndex(null)
  }

  const handleDrop = (index: number): void => {
    if (dragId) onReorder(dragId, index)
    endDrag()
  }

  const openMenu = (e: React.MouseEvent, tabId: string): void => {
    e.preventDefault()
    e.stopPropagation()
    // Right-clicking a tab also focuses it (like a browser).
    onActivate(tabId)
    const index = tabs.findIndex((tab) => tab.id === tabId)
    const entries: MenuEntry[] = [
      { label: t.ctxReload, onClick: () => window.muse.reloadTab(tabId) },
      { label: t.ctxDuplicate, onClick: () => window.muse.duplicateTab(tabId) },
      'separator',
      { label: t.ctxClose, onClick: () => onClose(tabId) },
      { label: t.ctxCloseOthers, onClick: () => window.muse.closeOtherTabs(tabId) }
    ]
    if (index < tabs.length - 1) {
      entries.push({ label: t.ctxCloseRight, onClick: () => window.muse.closeTabsToRight(tabId) })
    }
    setMenu({ x: e.clientX, y: e.clientY, items: entries })
  }

  return (
    <div className="tab-bar">
      {(canLeft || canRight) && (
        <button
          type="button"
          className="tab-scroll-arrow"
          aria-label={t.stripScrollLeft}
          title={t.stripScrollLeft}
          disabled={!canLeft}
          onClick={() => stripRef.current?.scrollBy({ left: -240, behavior: 'smooth' })}
        >
          ‹
        </button>
      )}
      <div
        className="tab-strip"
        ref={stripRef}
        onScroll={updateArrows}
        onWheel={(e) => {
          if (Math.abs(e.deltaY) > Math.abs(e.deltaX) && stripRef.current) {
            stripRef.current.scrollLeft += e.deltaY
          }
        }}
      >
        {tabs.map((tab, index) => (
          <button
            key={tab.id}
            type="button"
            data-tab-id={tab.id}
            className={[
              'tab',
              tab.active ? 'active' : '',
              tab.id === dragId ? 'dragging' : '',
              overIndex === index && dragId && dragId !== tab.id ? 'drop-target' : ''
            ]
              .filter(Boolean)
              .join(' ')}
            title={tab.label}
            draggable
            onClick={() => onActivate(tab.id)}
            onContextMenu={(e) => openMenu(e, tab.id)}
            onDragStart={(e) => {
              setDragId(tab.id)
              e.dataTransfer.effectAllowed = 'move'
              e.dataTransfer.setData('text/plain', tab.id)
            }}
            onDragOver={(e) => {
              if (!dragId) return
              e.preventDefault()
              e.dataTransfer.dropEffect = 'move'
              setOverIndex(index)
            }}
            onDragEnd={endDrag}
            onDrop={(e) => {
              e.preventDefault()
              handleDrop(index)
            }}
            onAuxClick={(e) => {
              if (e.button === 1) onClose(tab.id)
            }}
          >
            <span className="tab-avatar-wrap">
              <span
                className="tab-avatar"
                style={tab.avatar ? undefined : { background: avatarColorHex(tab.avatarColor) }}
              >
                {tab.avatar ? <img src={tab.avatar} alt="" /> : <span>{initial(tab.label)}</span>}
              </span>
              {tab.unread > 0 && <span className="tab-unread" aria-label={`${tab.unread}`} />}
            </span>
            <span className="tab-label">{tab.label}</span>
            <span className="tab-site">{tab.site === 'meta.ai' ? 'meta' : 'muse'}</span>
            <ProxyChip
              compact
              asSpan
              proxy={tab.proxy}
              hasProxy={proxied.has(tab.accountId)}
              vps={vpsRouteFor(tab.accountId)}
              onChangeIp={() => onChangeIp(tab.accountId)}
            />
            <span
              className="tab-close"
              role="button"
              aria-label={t.closeTab}
              title={t.closeTab}
              onClick={(e) => {
                e.stopPropagation()
                onClose(tab.id)
              }}
            >
              ✕
            </span>
          </button>
        ))}
      </div>
      {(canLeft || canRight) && (
        <button
          type="button"
          className="tab-scroll-arrow"
          aria-label={t.stripScrollRight}
          title={t.stripScrollRight}
          disabled={!canRight}
          onClick={() => stripRef.current?.scrollBy({ left: 240, behavior: 'smooth' })}
        >
          ›
        </button>
      )}
      <button type="button" className="tab-new" title={t.newTab} aria-label={t.newTab} onClick={onNew}>
        +
      </button>

      {menu && (
        <ContextMenu x={menu.x} y={menu.y} items={menu.items} onClose={() => setMenu(null)} />
      )}
    </div>
  )
}
