import { useEffect } from 'react'

export type MenuEntry = { label: string; onClick: () => void } | 'separator'

type Props = {
  x: number
  y: number
  items: MenuEntry[]
  onClose: () => void
}

/**
 * Small themed context menu anchored at a point. Rendered fixed, so it is
 * limited to the sidebar column (the Muse view is a native layer above the
 * content area). Closes on outside click, Escape, scroll or blur.
 */
export function ContextMenu({ x, y, items, onClose }: Props): JSX.Element {
  useEffect(() => {
    const onDown = (e: MouseEvent): void => {
      if (!(e.target as HTMLElement).closest('.context-menu')) onClose()
    }
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('mousedown', onDown)
    window.addEventListener('keydown', onKey)
    window.addEventListener('blur', onClose)
    return () => {
      window.removeEventListener('mousedown', onDown)
      window.removeEventListener('keydown', onKey)
      window.removeEventListener('blur', onClose)
    }
  }, [onClose])

  return (
    <div className="context-menu" style={{ left: x, top: y }} role="menu">
      {items.map((item, i) =>
        item === 'separator' ? (
          <div key={`sep-${i}`} className="context-sep" />
        ) : (
          <button
            key={item.label}
            type="button"
            role="menuitem"
            className="context-item"
            onClick={() => {
              onClose()
              item.onClick()
            }}
          >
            {item.label}
          </button>
        )
      )}
    </div>
  )
}
