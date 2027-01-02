// Builds the UI into `ui/` with fixed file names: `ui/assets/app.js`,
// `ui/assets/app.css` and `ui/index.html` (base `/`).
//
// Vite refuses to write into its own root, so the real Vite root is
// `ui-src/` (a folder holding the Vite entry) while `ui/` (framework: 'vanilla')
// is the output folder. Fixed names on purpose: Tauri embeds `ui/` at compile
// time and serves it from its own protocol, where the WebView2 HTTP cache kept an
// old hashed bundle even after the file was deleted. With fixed names an update
// is a new body for the same URL.
import { build } from 'vite'
import react from '@vitejs/plugin-react'
import { mkdtempSync, writeFileSync, rmSync, readFileSync, copyFileSync, existsSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const ui = resolve(import.meta.dirname, 'ui')
const entryDir = mkdtempSync(join(tmpdir(), 'museroom-ui-'))

writeFileSync(
  join(entryDir, 'index.html'),
  `<!doctype html>
<html lang="id">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>MuseRoom</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="${resolve(ui, 'main.tsx').replace(/\\/g, '/')}"></script>
  </body>
</html>
`
)

try {
  await build({
    root: entryDir,
    configFile: false,
    base: '/',
    plugins: [react()],
    logLevel: 'info',
    build: {
      outDir: ui,
      emptyOutDir: false,
      framework: 'vanilla',
      target: 'chrome110',
      sourcemap: false,
      rollupOptions: {
        output: {
          entryFileNames: 'assets/app.js',
          chunkFileNames: 'assets/app.js',
          assetFileNames: 'assets/app[extname]'
        }
      }
    }
  })
} finally {
  rmSync(entryDir, { recursive: true, force: true })
}
console.log('ui/ rebuilt: index.html + assets/app.js + assets/app.css')

// Ikon aplikasi + tray dari logo pintu asli (door-icon.b64.txt).
// Berkas ikon biner tidak bisa didorong lewat konektor GitHub (teks saja),
// jadi sumbernya teks base64 dan ikon dibuat ulang tiap build.
// GAGAL KERAS bila regenerasi gagal: installer CI tidak boleh diam-diam
// membawa ikon lama (analisa desktop 1.0.0).
const b64 = readFileSync(join(ui, 'door-icon.b64.txt'), 'utf8').trim()
if (!b64) throw new Error('door-icon.b64.txt kosong: ikon tidak bisa dibuat')
const doorPng = Buffer.from(b64, 'base64')
if (doorPng.length < 8 || doorPng.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a') {
  throw new Error('door-icon.b64.txt bukan PNG yang valid: ikon tidak bisa dibuat')
}
const src = join(tmpdir(), 'museroom-door-icon.png')
writeFileSync(src, doorPng)
const iconsDir = resolve(import.meta.dirname, 'src-tauri', 'icons')
execFileSync(process.platform === 'win32' ? 'npx.cmd' : 'npx', ['tauri', 'icon', src, '-o', iconsDir], {
  stdio: 'inherit',
  // Windows: berkas .cmd hanya bisa dijalankan lewat shell (Node >= 20.12).
  shell: process.platform === 'win32'
})
const traySrc = join(iconsDir, '32x32.png')
if (!existsSync(traySrc)) throw new Error('ikon 32x32.png tidak terbuat: tray tidak bisa dibuat')
copyFileSync(traySrc, resolve(import.meta.dirname, 'src-tauri', 'tray.png'))
for (const required of ['icon.ico', '32x32.png', '128x128.png', '128x128@2x.png']) {
  if (!existsSync(join(iconsDir, required))) {
    throw new Error(`ikon ${required} tidak terbuat dari logo pintu`)
  }
}
if (!existsSync(resolve(import.meta.dirname, 'src-tauri', 'tray.png'))) {
  throw new Error('tray.png tidak terbuat dari logo pintu')
}
console.log('icons regenerated from door logo')

// Verifikasi ikon hasil regenerasi: logo pintu hitam-putih, bukan ungu.
execFileSync(process.execPath, [
  resolve(import.meta.dirname, 'tools', 'verify-icon.mjs'),
  join(iconsDir, '128x128.png'),
  join(iconsDir, 'icon.png'),
  resolve(import.meta.dirname, 'src-tauri', 'tray.png')
], { stdio: 'inherit' })

// wireproxy.exe dari sumber terpin sama dengan Android (+ smoke di Windows).
execFileSync(process.execPath, [
  resolve(import.meta.dirname, 'tools', 'ensure-wireproxy.mjs')
], { stdio: 'inherit' })
