// Scope guard Musecore untuk Google Antigravity (PreToolUse hook) dan
// pemeriksaan manual (`node .agents/scope-check.mjs`).
//
// Aturan:
// - File di path terproteksi (lihat AGENTS.md) selalu ditolak.
// - Jika `.agents/task-scope.json` punya daftar `allowed`, hanya file yang
//   cocok dengan glob di daftar itu yang boleh diubah.
// - Perintah shell berbahaya (git reset/commit/push, installer, hapus paksa,
//   dependency baru, menyentuh data user) ditolak/ditanyakan.
//
// Hook Antigravity fail-open jika script error, jadi script ini selalu mencetak
// JSON keputusan dan keluar dengan kode 0.
import { readFileSync, existsSync } from 'node:fs'
import { resolve, dirname, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { execFileSync } from 'node:child_process'

const here = dirname(fileURLToPath(import.meta.url))
export const ROOT = resolve(here, '..')

// Path yang tidak boleh diubah agen tanpa permintaan eksplisit user.
export const PROTECTED = [
  '.git/**',
  '.agents/**',
  'AGENTS.md',
  'GEMINI.md',
  'node_modules/**',
  'src-tauri/target/**',
  'src-tauri/gen/**',
  'ui/assets/**',
  'ui/index.html',
  'package.json',
  'package-lock.json',
  'src-tauri/Cargo.toml',
  'src-tauri/Cargo.lock',
  'src-tauri/tauri.conf.json',
  'src-tauri/capabilities/**',
  'src-tauri/icons/**',
  'src-tauri/build.rs',
  'build-ui.mjs',
  'vite.config.ts',
  'tsconfig.json',
  '.gitignore'
]

export function globToRegExp(glob) {
  const g = String(glob).replace(/\\/g, '/')
  let re = ''
  for (let i = 0; i < g.length; i++) {
    const c = g[i]
    if (c === '*') {
      if (g[i + 1] === '*') {
        if (g[i + 2] === '/') {
          re += '(?:.*/)?'
          i += 2
        } else {
          re += '.*'
          i += 1
        }
      } else {
        re += '[^/]*'
      }
    } else if (c === '?') {
      re += '[^/]'
    } else {
      re += c.replace(/[.+^${}()|[\]\\]/g, '\\$&')
    }
  }
  return new RegExp('^' + re + '$', 'i')
}

function normalizeAbs(p, base) {
  let s = String(p || '').trim().replace(/\\/g, '/')
  if (s.startsWith('"') && s.endsWith('"')) s = s.slice(1, -1)
  s = s.replace(/^\/\/\?\//, '')
  if (!/^[a-zA-Z]:\//.test(s) && !s.startsWith('/')) {
    s = String(base || ROOT).replace(/\\/g, '/').replace(/\/+$/, '') + '/' + s
  }
  const parts = s.split('/')
  const drive = /^[a-zA-Z]:$/.test(parts[0]) ? parts.shift() : ''
  const out = []
  for (const seg of parts) {
    if (!seg || seg === '.') continue
    if (seg === '..') {
      if (out.length) out.pop()
      continue
    }
    out.push(seg)
  }
  return (drive ? drive + '/' : '/') + out.join('/')
}

export function toRepoRelative(p, base) {
  const abs = normalizeAbs(p, base)
  const root = normalizeAbs(ROOT)
  const a = abs.toLowerCase()
  const r = root.toLowerCase()
  if (a === r) return ''
  if (!a.startsWith(r + '/')) return null
  return abs.slice(root.length + 1)
}

export function loadScope() {
  const file = resolve(here, 'task-scope.json')
  if (!existsSync(file)) return { allowed: null, preexisting: [], note: '' }
  try {
    const raw = JSON.parse(readFileSync(file, 'utf8'))
    const allowed = Array.isArray(raw.allowed) && raw.allowed.length ? raw.allowed : null
    const preexisting = Array.isArray(raw.preexisting) ? raw.preexisting : []
    return { allowed, preexisting, note: raw.note || '' }
  } catch {
    return { allowed: null, preexisting: [], note: 'task-scope.json tidak valid' }
  }
}

/** @returns {{ok: boolean, reason?: string}} */
export function checkFile(rel, scope = loadScope()) {
  if (rel === null) {
    return {
      ok: false,
      reason: 'Path di luar repo musecore (termasuk ../muse-core-bak) tidak boleh diubah.'
    }
  }
  const r = rel.replace(/\\/g, '/')
  for (const pat of PROTECTED) {
    if (globToRegExp(pat).test(r)) {
      return {
        ok: false,
        reason: `Path terproteksi (${pat}): ${r}. Minta izin user dulu sebelum mengubahnya (lihat AGENTS.md).`
      }
    }
  }
  if (scope.allowed) {
    const match = scope.allowed.some((g) => globToRegExp(g).test(r))
    if (!match) {
      return {
        ok: false,
        reason: `Di luar scope tugas: ${r}. File yang diizinkan hanya: ${scope.allowed.join(', ')}. Berhenti dan tanya user bila perbaikan memang butuh file ini.`
      }
    }
  }
  return { ok: true }
}

function checkCommand(cmd) {
  const c = String(cmd || '')
  const deny = [
    [/\bgit\s+(?:-\S+\s+)*(commit|push|reset|stash|restore|clean|rebase|merge)\b/i, 'operasi git yang mengubah riwayat/kerja (commit/push/reset/stash/restore/clean/rebase)'],
    [/\bgit\s+checkout\s+--\b/i, 'git checkout -- (menimpa perubahan)'],
    [/\bgit\s+add\b/i, 'git add tanpa diminta'],
    [/\b(?:tauri\s+build|cargo\s+tauri\s+build)\b/i, 'membangun installer tanpa diminta'],
    [/setup\.exe\b/i, 'menjalankan installer'],
    [/Local\\Musecore\\musecore\.exe/i, 'menjalankan aplikasi terpasang terhadap data user'],
    [/\b(?:rm\s+-[a-z]*r[a-z]*f|rm\s+-[a-z]*f[a-z]*r|rmdir\s+\/s|del\s+\/s|Remove-Item\b[^\n]*-Recurse)\b/i, 'hapus rekursif/paksa'],
    [/\b(?:cargo\s+add|npm\s+(?:install|i)\s+[^\s-]|pnpm\s+add|yarn\s+add)\b/i, 'menambah dependency baru'],
    [/(?:Remove-Item|Set-Content|Add-Content|Out-File|Copy-Item|Move-Item|\brm\b|\bdel\b|\b>\b)[^\n]*(?:id\.noobicore\.musecore|%APPDATA%|\$env:APPDATA)/i, 'mengubah data user di %APPDATA%'],
    [/\b(?:id\.noobicore\.musecore)\b[^\n]*(?:Remove-Item|Set-Content|Out-File|\brm\b|\bdel\b)/i, 'mengubah data user di %APPDATA%']
  ]
  for (const [re, label] of deny) {
    if (re.test(c)) return { decision: 'deny', reason: `Perintah ditolak scope guard: ${label}.` }
  }
  const ask = [
    [/\bgit\s+(?:-\S+\s+)*checkout\b/i, 'mengganti branch/file kerja'],
    [/\b(?:npm\s+install|npm\s+ci|cargo\s+update)\b/i, 'mengubah dependency/lockfile'],
    [/\b(?:npx\s+tauri\s+(?:build|dev)|cargo\s+tauri\s+(?:build|dev))\b/i, 'menjalankan Tauri build/dev']
  ]
  for (const [re, label] of ask) {
    if (re.test(c)) return { decision: 'ask', reason: `Scope guard minta konfirmasi user: ${label}.` }
  }
  return { decision: 'allow' }
}

function handleHook() {
  let input = ''
  try {
    input = readFileSync(0, 'utf8')
  } catch {
    return { decision: 'allow' }
  }
  let payload
  try {
    payload = JSON.parse(input)
  } catch {
    return { decision: 'allow' }
  }
  const tool = payload?.toolCall?.name || ''
  const args = payload?.toolCall?.args || {}
  const base = payload?.cwd || payload?.workspacePaths?.[0] || ROOT

  if (tool === 'run_command') {
    return checkCommand(args.CommandLine ?? args.command ?? args.Command ?? '')
  }

  const fileTool = /^(write_file|edit_file|write_to_file|replace_file_content|multi_replace_file_content)$/i
  if (fileTool.test(tool)) {
    const rawPath =
      args.Path ?? args.path ?? args.TargetFile ?? args.AbsolutePath ?? args.absolute_path ?? args.file_path
    if (!rawPath) return { decision: 'allow' }
    const rel = toRepoRelative(rawPath, base)
    const res = checkFile(rel, loadScope())
    if (!res.ok) return { decision: 'deny', reason: res.reason }
  }
  return { decision: 'allow' }
}

function runCli() {
  if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    // Mode hook (stdin JSON) atau mode cek manual.
    if (process.argv.includes('--check')) {
      return checkWorkingTree()
    }
    let decision
    try {
      decision = handleHook()
    } catch (err) {
      // Fail closed untuk error internal: lebih aman menolak.
      decision = { decision: 'deny', reason: `Scope guard error: ${err?.message || err}` }
    }
    process.stdout.write(JSON.stringify(decision) + '\n')
    process.exit(0)
  }
}

function checkWorkingTree() {
  const scope = loadScope()
  let out = ''
  try {
    out = execFileSync('git', ['status', '--porcelain', '-uall'], { cwd: ROOT, encoding: 'utf8' })
  } catch (err) {
    console.error('gagal menjalankan git status:', err?.message || err)
    process.exit(1)
  }
  const pre = new Set(scope.preexisting.map((p) => String(p).replace(/\\/g, '/')))
  // File guard sendiri (dibuat user, bukan oleh agen) tidak dihitung.
  const guard = new Set(['AGENTS.md', 'GEMINI.md'])
  const files = []
  for (const line of out.split(/\r?\n/)) {
    if (!line.trim()) continue
    let p = line.slice(3).trim()
    if (p.includes(' -> ')) p = p.split(' -> ').pop()
    p = p.replace(/^"|"$/g, '').replace(/\\/g, '/')
    if (pre.has(p) || guard.has(p) || p.startsWith('.agents/')) continue
    files.push(p)
  }
  if (!files.length) {
    console.log('Tidak ada perubahan di luar baseline.')
    return
  }
  let bad = 0
  for (const f of files) {
    const res = checkFile(f, scope)
    if (res.ok) {
      console.log(`OK        ${f}`)
    } else {
      bad++
      console.log(`VIOLATION ${f}\n          ${res.reason}`)
    }
  }
  if (scope.allowed) console.log(`\nScope diizinkan: ${scope.allowed.join(', ')}`)
  else console.log('\n(task-scope.json belum berisi "allowed"; hanya path terproteksi yang dicek)')
  console.log(bad ? `\n${bad} file di luar scope.` : '\nSemua perubahan sesuai scope.')
  process.exit(bad ? 2 : 0)
}

runCli()
