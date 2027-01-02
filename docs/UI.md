# UI MuseRoom Desktop

Dashboard memakai konsep **Grid kartu** (mockup konsep 3) dan tidak boleh
berbeda dari mockup: tanpa panel samping; kepala dashboard logo kiri +
tombol +Akun/+Proxy/+VPN/ⓘ; tiga kartu ringkasan (Akun bangun, Monitoring
Webshare, VPN); judul "Akun kamu"; grid kartu akun (nama + menu ⋮, avatar,
pill Bangun/Tidur + pill jalur, IP + data hari ini, tombol Buka chat
sepenuh lebar). Radius kartu 18px, gap 14px.

Kartu Monitoring dan VPN adalah tombol: klik membuka detail per grup
Webshare (sisa/terpakai/kuota/reset/daftar proxy, segarkan, edit nama,
ganti API key, hapus grup) dan daftar profil VPN (status,
hubungkan/putuskan, edit, hapus).

Kepala chat sempit: ‹ Kembali ke Muse, strip avatar (gulir roda mouse,
ketuk untuk pindah), nama + jalur/IP, menu ⋮. Dialog +VPN hanya
WireGuard: nama + tempel/pilih file `.conf` + negara; edit profil
mengosongkan `.conf` berarti mempertahankan yang tersimpan.

Teks UI dua bahasa (ID/EN) di `ui/i18n.ts`, selalu berpasangan.
