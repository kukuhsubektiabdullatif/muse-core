import type { MuseApi } from './bridge'

declare global {
  interface Window {
    muse: MuseApi
  }
}

export {}
