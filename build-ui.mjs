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
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const ui = resolve(import.meta.dirname, 'ui')
const entryDir = mkdtempSync(join(tmpdir(), 'musecore-ui-'))

writeFileSync(
  join(entryDir, 'index.html'),
  `<!doctype html>
<html lang="id">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Musecore</title>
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
