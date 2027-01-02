// Verifikasi ikon MuseRoom: logo pintu hitam-putih, bukan ikon ungu lama.
// Membaca PNG (128x128 hasil regenerasi tauri icon, dan/atau PNG hasil
// ekstrak ikon .exe di CI) dan gagal bila warna ungu dominan atau
// hitam-putih tidak dominan. Tanpa dependensi: decoder PNG minimal
// (8-bit RGB/RGBA non-interlaced, seperti keluaran tauri icon).
import { readFileSync } from 'node:fs'
import { inflateSync } from 'node:zlib'

function decodePng(buf) {
  if (buf.readUInt32BE(0) !== 0x89504e47) throw new Error('bukan PNG')
  let off = 8
  let width = 0
  let height = 0
  let bitDepth = 0
  let colorType = 0
  const idat = []
  while (off < buf.length) {
    const len = buf.readUInt32BE(off)
    const type = buf.toString('ascii', off + 4, off + 8)
    const data = buf.subarray(off + 8, off + 8 + len)
    if (type === 'IHDR') {
      width = data.readUInt32BE(0)
      height = data.readUInt32BE(4)
      bitDepth = data[8]
      colorType = data[9]
      if (data[12] !== 0) throw new Error('PNG interlaced tidak didukung')
    } else if (type === 'IDAT') {
      idat.push(data)
    } else if (type === 'IEND') {
      break
    }
    off += 12 + len
  }
  if (bitDepth !== 8 || (colorType !== 6 && colorType !== 2)) {
    throw new Error(`format PNG tak terduga depth=${bitDepth} type=${colorType}`)
  }
  const bpp = colorType === 6 ? 4 : 3
  const stride = width * bpp
  const raw = inflateSync(Buffer.concat(idat))
  const out = Buffer.alloc(height * stride)
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)]
    const row = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1))
    const prev = y ? out.subarray((y - 1) * stride, y * stride) : null
    const cur = out.subarray(y * stride, (y + 1) * stride)
    for (let x = 0; x < stride; x++) {
      const a = x >= bpp ? cur[x - bpp] : 0
      const b = prev ? prev[x] : 0
      const c = prev && x >= bpp ? prev[x - bpp] : 0
      let v = row[x]
      if (filter === 1) v = (v + a) & 255
      else if (filter === 2) v = (v + b) & 255
      else if (filter === 3) v = (v + ((a + b) >> 1)) & 255
      else if (filter === 4) {
        const p = a + b - c
        const pa = Math.abs(p - a)
        const pb = Math.abs(p - b)
        const pc = Math.abs(p - c)
        v = (v + (pa <= pb && pa <= pc ? a : pb <= pc ? b : c)) & 255
      } else if (filter !== 0) throw new Error(`filter PNG ${filter}`)
      cur[x] = v
    }
  }
  return { width, height, bpp, pixels: out }
}

let failed = false
for (const path of process.argv.slice(2)) {
  const { width, height, bpp, pixels } = decodePng(readFileSync(path))
  let opaque = 0
  let bw = 0
  let purple = 0
  for (let i = 0; i < pixels.length; i += bpp) {
    const r = pixels[i]
    const g = pixels[i + 1]
    const b = pixels[i + 2]
    const a = bpp === 4 ? pixels[i + 3] : 255
    if (a < 128) continue
    opaque++
    if (Math.abs(r - g) < 24 && Math.abs(g - b) < 24) bw++
    if (r > 60 && b > 60 && g < r - 30 && g < b - 30) purple++
  }
  const bwPct = opaque ? (bw / opaque) * 100 : 0
  const purplePct = opaque ? (purple / opaque) * 100 : 0
  console.log(
    `${path}: ${width}x${height} opaque=${opaque} hitam-putih=${bwPct.toFixed(1)}% ungu=${purplePct.toFixed(2)}%`
  )
  if (opaque === 0 || bwPct < 90 || purplePct > 1) {
    console.error(`GAGAL: ${path} bukan logo pintu hitam-putih`)
    failed = true
  }
}
if (failed) process.exit(1)
console.log('Ikon terverifikasi: logo pintu hitam-putih, bukan ungu.')
