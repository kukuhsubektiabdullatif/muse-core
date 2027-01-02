// Pastikan src-tauri/wireproxy.exe ada, dibangun dari sumber terpin yang
// sama persis dengan MuseRoom Android (windtf/wireproxy @
// e00074911d2e8b23bac6b74703fa1a2b522cff2b). Dipanggil build-ui.mjs supaya
// CI Windows yang hanya menjalankan `npm run build` tetap membangun
// wireproxy + smoke configtest bentuk Proton sebelum tauri build.
// Di CI (GITHUB_ACTIONS) kegagalan = gagal keras; lokal tanpa Go hanya
// peringatan keras (cargo test lokal bisa pakai placeholder kosong).
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const PIN = 'e00074911d2e8b23bac6b74703fa1a2b522cff2b'
const root = resolve(import.meta.dirname, '..')
const target = join(root, 'src-tauri', 'wireproxy.exe')
const inCi = process.env.GITHUB_ACTIONS === 'true'

if (existsSync(target) && statSync(target).size > 1024 * 1024) {
  console.log('wireproxy.exe sudah ada, lewati build')
  process.exit(0)
}

function run(cmd, args, opts = {}) {
  execFileSync(cmd, args, { stdio: 'inherit', ...opts })
}

try {
  run('go', ['version'])
} catch {
  const msg = 'Go tidak ada: wireproxy.exe tidak bisa dibangun dari sumber terpin'
  if (inCi) throw new Error(msg)
  console.warn(`PERINGATAN: ${msg}. Installer tidak akan membawa VPN WireGuard.`)
  process.exit(0)
}

const work = mkdtempSync(join(tmpdir(), 'museroom-wireproxy-'))
const src = join(work, 'wireproxy')
run('git', ['clone', 'https://github.com/windtf/wireproxy.git', src])
run('git', ['-C', src, 'checkout', PIN])
const head = execFileSync('git', ['-C', src, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
if (head !== PIN) throw new Error(`pin wireproxy meleset: ${head}`)
run('go', ['build', '-trimpath', '-o', target, './cmd/wireproxy'], {
  cwd: src,
  env: { ...process.env, CGO_ENABLED: '0', GOOS: 'windows', GOARCH: 'amd64' }
})
console.log(`wireproxy.exe dibangun dari pin ${PIN}`)

// Smoke: configtest bentuk Proton ternormalisasi desktop ([Socks5]).
// Kunci dummy dibuat di sini, bukan kunci nyata.
if (process.platform === 'win32') {
  const keygen = join(work, 'keygen.go')
  writeFileSync(
    keygen,
    [
      'package main',
      'import ("crypto/ecdh"; "crypto/rand"; "encoding/base64"; "fmt")',
      'func main() {',
      ' for i := 0; i < 2; i++ {',
      '  k, _ := ecdh.X25519().GenerateKey(rand.Reader)',
      '  fmt.Println(base64.StdEncoding.EncodeToString(k.Bytes()))',
      '  fmt.Println(base64.StdEncoding.EncodeToString(k.PublicKey().Bytes()))',
      ' }',
      '}'
    ].join('\n')
  )
  const keys = execFileSync('go', ['run', keygen], { encoding: 'utf8' }).trim().split(/\s+/)
  if (keys.length < 4) throw new Error('kunci smoke wireproxy gagal dibuat')
  const conf = join(work, 'smoke.conf')
  writeFileSync(
    conf,
    [
      '[Interface]',
      `PrivateKey = ${keys[0]}`,
      'Address = 10.2.0.2/32, 2a07:b944::2:2/128',
      'MTU = 1280',
      'DNS = 10.2.0.1, 2a07:b944::2:1',
      '[Peer]',
      `PublicKey = ${keys[3]}`,
      'Endpoint = 127.0.0.1:51820',
      'AllowedIPs = 0.0.0.0/0, ::/0',
      'PersistentKeepalive = 25',
      '[Socks5]',
      'BindAddress = 127.0.0.1:25347',
      ''
    ].join('\n')
  )
  run(target, ['-n', '-c', conf])
  console.log('smoke wireproxy: configtest conf ala Proton OK')
}
