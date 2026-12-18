import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// The UI is bundled into `ui/` by `npm run build` (`build-ui.mjs`): Vite writes
// `dist/`, then the bundle is copied over with fixed file names. Vite refuses
// to build into its own `root`, which is why `dist/` is a separate folder.
//
// Fixed names on purpose: Tauri embeds `ui/` at compile time and serves it from
// its own protocol, where the WebView2 HTTP cache kept an old hashed bundle even
// after the file was deleted. With fixed names an update is a new body for the
// same URL.
export default defineConfig({
  root: 'ui',
  base: '/',
  plugins: [react()],
  clearScreen: false,
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'chrome110',
    sourcemap: false,
    rollupOptions: {
      output: {
        entryFileNames: 'assets/app.js',
        chunkFileNames: 'assets/[name].js',
        assetFileNames: 'assets/[name][extname]'
      }
    }
  }
})
