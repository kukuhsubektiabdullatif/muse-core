#!/usr/bin/env bash
# Bailian staging wireproxy: sumber terpin, smoke, cross-build Android.
# Lihat BAILIAN-WIREPROXY.md. Argumen: direktori proyek app/.
set -u
APP_DIR="${1:-.}"
stage="mulai"
trap 'echo "::error title=wireproxy::gagal di tahap $stage (exit $?)"' ERR
set -e

if ! command -v go >/dev/null 2>&1 || ! command -v git >/dev/null 2>&1; then
  echo "::warning title=wireproxy::Go/git tidak ada, libwireproxy.so tidak dibangun"
  exit 0
fi
go version

stage="clone"
SRC=/tmp/wireproxy-museroom
if [ ! -d "$SRC/.git" ]; then
  git clone https://github.com/windtf/wireproxy.git "$SRC"
fi
cd "$SRC"
stage="checkout-terpin"
git checkout e00074911d2e8b23bac6b74703fa1a2b522cff2b

stage="patch-android-landlock"
# Landlock (sandbox Linux wireproxy) tidak cocok di Android/SELinux:
# lock()/lockNetwork() dilewati hanya bila env MUSEROOM_NO_LANDLOCK=1
# dipasang aplikasi. Di luar itu perilaku upstream utuh.
python3 - <<'PYEOF'
import pathlib
p = pathlib.Path("cmd/wireproxy/main.go")
s = p.read_text()
s = s.replace("func lock(stage string, roFilles ...string) {",
  'func lock(stage string, roFilles ...string) {\n\tif os.Getenv("MUSEROOM_NO_LANDLOCK") == "1" { return }', 1)
s = s.replace("func lockNetwork(sections []wireproxy.RoutineSpawner, infoAddr *string) {",
  'func lockNetwork(sections []wireproxy.RoutineSpawner, infoAddr *string) {\n\tif os.Getenv("MUSEROOM_NO_LANDLOCK") == "1" { return }', 1)
assert s.count("MUSEROOM_NO_LANDLOCK") == 2, "patch landlock tidak menempel"
p.write_text(s)
PYEOF

stage="build-smoke-linux"
CGO_ENABLED=0 go build -trimpath -o /tmp/wireproxy-linux ./cmd/wireproxy

stage="kunci-smoke"
cat > /tmp/wireproxy-keygen.go <<'GO'
package main

import (
	"crypto/ecdh"
	"crypto/rand"
	"encoding/base64"
	"fmt"
)

func main() {
	for i := 0; i < 2; i++ {
		k, _ := ecdh.X25519().GenerateKey(rand.Reader)
		fmt.Println(base64.StdEncoding.EncodeToString(k.Bytes()))
		fmt.Println(base64.StdEncoding.EncodeToString(k.PublicKey().Bytes()))
	}
}
GO
mapfile -t KEYS < <(go run /tmp/wireproxy-keygen.go)
[ "${#KEYS[@]}" -ge 4 ]

# Bentuk ternormalisasi conf ala Proton: alamat+DNS IPv4/IPv6,
# AllowedIPs tunggal 0.0.0.0/0, ::/0, MTU 1280, keepalive.
cat > /tmp/wireproxy-smoke.conf <<CONF
[Interface]
PrivateKey = ${KEYS[0]}
Address = 10.2.0.2/32, 2a07:b944::2:2/128
MTU = 1280
DNS = 10.2.0.1, 2a07:b944::2:1
[Peer]
PublicKey = ${KEYS[3]}
Endpoint = 127.0.0.1:51820
AllowedIPs = 0.0.0.0/0, ::/0
PersistentKeepalive = 25
[http]
BindAddress = 127.0.0.1:25345
CONF
# Configtest bentuk mentah Proton (komentar + AllowedIPs ganda) juga
# harus terbaca parser; aplikasi menormalisasinya sebelum runtime.
cat > /tmp/wireproxy-proton-raw.conf <<CONF
# Key for dummy
[Interface]
PrivateKey = ${KEYS[0]}
Address = 10.2.0.2/32, 2a07:b944::2:2/128
DNS = 10.2.0.1, 2a07:b944::2:1
[Peer]
PublicKey = ${KEYS[3]}
Endpoint = 127.0.0.1:51820
# For Windows
AllowedIPs = 0.0.0.0/1, 128.0.0.0/1, ::/1, 8000::/1
# For Linux, Android, routers, etc.
AllowedIPs = 0.0.0.0/0, ::/0
PersistentKeepalive = 25
[http]
BindAddress = 127.0.0.1:25346
CONF
MUSEROOM_NO_LANDLOCK=1 /tmp/wireproxy-linux -n -c /tmp/wireproxy-proton-raw.conf
echo "::notice title=wireproxy::configtest conf ala Proton OK"

stage="smoke-proxy-lokal"
/tmp/wireproxy-linux -c /tmp/wireproxy-smoke.conf > /tmp/wireproxy-smoke.log 2>&1 &
WP_PID=$!
LISTENING=0
for i in $(seq 1 50); do
  if (exec 3<>/dev/tcp/127.0.0.1/25345) 2>/dev/null; then LISTENING=1; break; fi
  sleep 0.2
done
if [ "$LISTENING" != 1 ] || ! kill -0 "$WP_PID" 2>/dev/null; then
  echo "::error title=wireproxy::smoke gagal, log: $(tail -5 /tmp/wireproxy-smoke.log | tr '\n' ' ')"
  kill "$WP_PID" 2>/dev/null || true
  exit 1
fi
echo "::notice title=wireproxy::smoke OK, proxy HTTP lokal mendengar"
kill "$WP_PID" 2>/dev/null || true

stage="cross-build-arm64"
mkdir -p "$APP_DIR/src/main/jniLibs/arm64-v8a"
CGO_ENABLED=0 GOOS=android GOARCH=arm64 go build -trimpath -ldflags "-s -w" \
  -o "$APP_DIR/src/main/jniLibs/arm64-v8a/libwireproxy.so" ./cmd/wireproxy
echo "::notice title=wireproxy::cross-build arm64 selesai"
