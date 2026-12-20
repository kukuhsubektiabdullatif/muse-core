/** The 8 avatar colours (same ids as the Rust `AVATAR_COLORS`). */
export type AvatarColorId =
  | 'arang'
  | 'biru'
  | 'hutan'
  | 'plum'
  | 'burgundi'
  | 'hijau_laut'
  | 'tanah'
  | 'baja'

export const AVATAR_COLOR_IDS: AvatarColorId[] = [
  'arang',
  'biru',
  'hutan',
  'plum',
  'burgundi',
  'hijau_laut',
  'tanah',
  'baja'
]

/** Swatch colour per avatar colour id (works on dark and light themes). */
export const AVATAR_COLOR_HEX: Record<AvatarColorId, string> = {
  arang: '#3a4156',
  biru: '#2563eb',
  hutan: '#2f7d5b',
  plum: '#7c3aed',
  burgundi: '#8e2f4a',
  hijau_laut: '#0f766e',
  tanah: '#9a5b2e',
  baja: '#64748b'
}

export function avatarColorHex(color: string | null | undefined): string {
  if (color && color in AVATAR_COLOR_HEX) return AVATAR_COLOR_HEX[color as AvatarColorId]
  return AVATAR_COLOR_HEX.arang
}

/**
 * Image shown inside an avatar circle: the custom JPEG photo wins over the
 * Muse-captured avatar, falling back to `null` (initial letter on the colour).
 */
export function avatarImage(account: {
  avatarPhoto?: string | null
  avatar?: string | null
}): string | null {
  return account.avatarPhoto || account.avatar || null
}

export function initialOf(label: string): string {
  const trimmed = label.trim()
  return trimmed ? trimmed.charAt(0).toUpperCase() : '?'
}

/** Approximate decoded byte length of a base64 data URL. */
export function dataUrlBytes(dataUrl: string): number {
  const body = dataUrl.slice(dataUrl.indexOf(',') + 1)
  const padding = body.endsWith('==') ? 2 : body.endsWith('=') ? 1 : 0
  return Math.max(0, Math.floor((body.length * 3) / 4) - padding)
}

/**
 * Converts a picked image into a JPEG data URL ≤ `maxBytes` (spec: 256 KB):
 * square-ish fit scaled down to at most 512 px and re-encoded with falling
 * JPEG quality until it fits.
 */
export async function fileToJpegDataUrl(file: File, maxBytes = 256 * 1024): Promise<string> {
  if (!file.type.startsWith('image/')) throw new Error('not an image')
  const url = URL.createObjectURL(file)
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image()
      el.onload = () => resolve(el)
      el.onerror = () => reject(new Error('unreadable image'))
      el.src = url
    })
    const naturalW = img.naturalWidth || 1
    const naturalH = img.naturalHeight || 1
    for (const maxDim of [512, 384, 256, 160]) {
      const ratio = Math.min(1, maxDim / Math.max(naturalW, naturalH))
      const w = Math.max(1, Math.round(naturalW * ratio))
      const h = Math.max(1, Math.round(naturalH * ratio))
      const canvas = document.createElement('canvas')
      canvas.width = w
      canvas.height = h
      const ctx = canvas.getContext('2d')
      if (!ctx) break
      ctx.fillStyle = '#ffffff'
      ctx.fillRect(0, 0, w, h)
      ctx.drawImage(img, 0, 0, w, h)
      for (const quality of [0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.25]) {
        const dataUrl = canvas.toDataURL('image/jpeg', quality)
        if (dataUrlBytes(dataUrl) <= maxBytes) return dataUrl
      }
    }
  } finally {
    URL.revokeObjectURL(url)
  }
  throw new Error('too large')
}
