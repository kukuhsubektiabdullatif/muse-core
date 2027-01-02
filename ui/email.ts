import type { Account } from './types'

/** Trims an email field; an empty value means "no email stored". */
export function cleanEmail(value: string): string {
  return value.trim()
}

/** Loose sanity check; the real proof is Muse accepting the login. */
export function isValidEmail(value: string): boolean {
  const v = cleanEmail(value)
  if (!v || v.length > 254) return false
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v)
}

/**
 * Gmail treats dots and `+alias` as the same mailbox (`googlemail.com` too).
 * Returns the canonical address, or null for non-Gmail domains.
 */
export function gmailCanonical(value: string): string | null {
  const v = cleanEmail(value).toLowerCase()
  const at = v.lastIndexOf('@')
  if (at <= 0) return null
  const local = v.slice(0, at)
  const domain = v.slice(at + 1)
  if (domain !== 'gmail.com' && domain !== 'googlemail.com') return null
  const base = local.split('+')[0].replace(/\./g, '')
  return `${base}@gmail.com`
}

export type EmailConflict = {
  kind: 'exact' | 'alias'
  account: Account
  /** 1-based position in the account list, shown as "account 02". */
  position: number
}

/**
 * Finds another account using the same email: exact match (case-insensitive)
 * or a Gmail alias variant. Returns null when the address is free.
 */
export function findEmailConflict(
  accounts: Account[],
  email: string,
  excludeId?: string
): EmailConflict | null {
  const v = cleanEmail(email)
  if (!v) return null
  const lower = v.toLowerCase()
  const canonical = gmailCanonical(v)
  let alias: EmailConflict | null = null
  for (let i = 0; i < accounts.length; i++) {
    const other = accounts[i]
    if (other.id === excludeId) continue
    const otherEmail = cleanEmail(other.email ?? '')
    if (!otherEmail) continue
    if (otherEmail.toLowerCase() === lower) {
      return { kind: 'exact', account: other, position: i + 1 }
    }
    if (!alias && canonical && gmailCanonical(otherEmail) === canonical) {
      alias = { kind: 'alias', account: other, position: i + 1 }
    }
  }
  return alias
}

/** "02" style account number for messages. */
export function accountPosition(position: number): string {
  return String(position).padStart(2, '0')
}
