import { useSyncExternalStore } from 'react'

// Sumber data tunggal kelompok kuota Webshare: kartu kelompok di drawer
// Proxy dan pill kuota topbar membaca state yang sama, jadi Refresh di
// kartu langsung memperbarui pill tanpa menunggu polling.

export interface QuotaGroup {
  id: string
  name: string
  hosts: string[]
  usedBytes: number
  quotaBytes: number
  projected: boolean
  periodStart: string
  periodEnd: string
  updatedAtUnix: number
  stale: boolean
  lastError: string
  officialOk: boolean
  needsKey: boolean
  degraded: boolean
  nextRetryUnix: number
}

let groups: QuotaGroup[] = []
const listeners = new Set<() => void>()

export function setQuotaGroups(next: QuotaGroup[]): void {
  groups = next
  listeners.forEach((fn) => fn())
}

function subscribe(fn: () => void): () => void {
  listeners.add(fn)
  return () => listeners.delete(fn)
}

export function useQuotaGroups(): QuotaGroup[] {
  return useSyncExternalStore(subscribe, () => groups)
}
