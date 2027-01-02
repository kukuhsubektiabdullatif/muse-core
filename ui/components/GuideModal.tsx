import { useEffect, useState } from 'react'
import { useI18n } from '../I18nContext'

type Props = { onClose: () => void }

const TABS_ID: { title: string; steps: string[] }[] = [
  {
    title: 'Cara pakai',
    steps: [
      'Tambah akun lewat tombol + Akun di beranda, pilih jalurnya, lalu login Muse di dalamnya. Tiap akun punya sesi sendiri, tidak bocor antar akun.',
      'Ketuk Buka chat pada kartu akun untuk membukanya. Di dalam chat, strip avatar di kepala untuk pindah akun dan ‹ Kembali ke Muse untuk pulang ke beranda. Menutup jendela utama hanya menyembunyikan ke tray, pekerjaan tidak terjeda; keluar penuh dari menu tray.',
      'Bila nyangkut di halaman lain seperti GitHub, menu ⋮ di kepala chat punya Halaman utama Muse untuk pulang ke muse.ai.',
      'Strip avatar bisa digulir dengan roda mouse; pindah akun tetap ketuk avatarnya. Menu ⋮ tiap kartu berisi ganti jalur, zona waktu & bahasa, avatar, nama, tes kecepatan, tidurkan, dan hapus akun.'
    ]
  },
  {
    title: 'Proxy & Monitoring',
    steps: [
      'Tombol + Proxy: tempel API key Webshare, proxy grup itu muncul dan bisa dipilih per akun lewat menu Ganti jalur. Kuota dibagi satu grup, bukan per proxy.',
      'Kartu ringkasan di beranda menampilkan akun bangun, sisa kuota resmi Webshare, dan status VPN, termasuk pemakaian di luar MuseRoom.',
      'Akun bisa memakai Proxy, VPN, atau jaringan PC langsung. Ganti jalur dari menu ⋮ kartu akun; zona waktu dan bahasa mengikuti negara jalur itu, bisa diatur manual per akun.',
      'VPN memakai WireGuard: tombol + VPN, tempel isi file .conf dari Proton VPN atau pilih filenya, sama seperti di Android. Profil tersimpan bisa diedit (nama/negara/.conf baru), dihubungkan, diputuskan, dan dihapus dari dialog yang sama.',
      'Kartu Monitoring dan VPN di beranda bisa diklik: Monitoring membuka detail per grup Webshare (sisa, terpakai, kuota, reset, daftar proxy) dengan segarkan, edit nama, ganti API key, dan hapus grup; VPN membuka daftar profil dan statusnya.'
    ]
  },
  {
    title: 'Cadangan HP/PC',
    steps: [
      'ⓘ lalu Cadangan: Ekspor .mrbak membuat satu berkas terenkripsi kata sandi buatanmu. Berkas yang sama bisa diimpor di MuseRoom Android, dan cadangan dari HP bisa diimpor di sini.',
      'Impor memilih Gabung (akun bernama sama dilewati) atau Ganti semua. Kata sandi salah ditolak dan data lama tidak berubah; salinan undo otomatis disimpan.',
      'Sesi login tidak ikut cadangan, jadi sesudah impor login tiap akun sekali lagi. Tanpa kata sandi berkas tidak bisa dibuka siapa pun, jangan kirim kata sandinya ke siapa pun.'
    ]
  },
  {
    title: 'Notifikasi',
    steps: [
      'Akun yang butuh persetujuan memunculkan notifikasi Windows dengan tombol Izinkan, Selalu izinkan, dan Tolak langsung dari notifikasi, tanpa membuka chat dulu.',
      'Pekerjaan selesai dan balasan belum terbaca muncul sebagai notifikasi ringkas yang bisa diperluas untuk melihat detailnya, dan bisa digeser hilang.',
      'Notifikasi bisa dimatikan di Pengaturan. Akun yang sedang bekerja tidak ditidurkan otomatis.'
    ]
  },
  {
    title: 'Update',
    steps: [
      'Nomor versi tampil di ⓘ, bagian Tentang.',
      'Tombol Cek update di Tentang memeriksa rilis terbaru tanpa mengirim data apa pun.',
      'Bila ada update, unduh installernya dan pasang menimpa versi lama. Data akun, proxy, dan pengaturan tetap, tidak perlu uninstall.'
    ]
  }
]

const TABS_EN: { title: string; steps: string[] }[] = [
  {
    title: 'How to use',
    steps: [
      'Add an account with the + Account button on the home screen, pick its route, then sign in to Muse inside it. Each account has its own session.',
      'Click Open chat on an account card. Inside the chat, the avatar strip switches accounts and Back to Muse returns home. Closing the main window only hides it to the tray; work is not paused. Quit fully from the tray menu.',
      'If you get stuck on another page such as GitHub, the ⋮ menu in the chat header has Muse home page to return to muse.ai.',
      'The avatar strip scrolls with the mouse wheel; click an avatar to switch. Each card ⋮ menu has change route, timezone & language, avatar, rename, speed test, sleep, and delete.'
    ]
  },
  {
    title: 'Proxy & Monitoring',
    steps: [
      '+ Proxy button: paste a Webshare API key and that group of proxies appears for per-account selection via Change route. The quota is shared by the whole group.',
      'The summary cards on the home screen show accounts awake, official Webshare quota left, and VPN status, including usage outside MuseRoom.',
      'An account can use a Proxy, a VPN, or the PC network directly. Change route from the card ⋮ menu; timezone and language follow the route country and can be set manually per account.',
      'VPN is WireGuard: + VPN button, paste a Proton VPN .conf file or pick the file, just like Android. Saved profiles can be edited (name/country/new .conf), connected, disconnected, and deleted in the same dialog.',
      'The Monitoring and VPN cards on the home screen are clickable: Monitoring opens per-group Webshare detail (left, used, quota, reset, proxy list) with refresh, rename, replace API key, and delete group; VPN opens the profile list and status.'
    ]
  },
  {
    title: 'Phone/PC backup',
    steps: [
      'ⓘ then Backup: Export .mrbak creates one password-encrypted file. The same file imports in MuseRoom Android, and a phone backup imports here.',
      'Import merges (same-name accounts are skipped) or replaces everything. A wrong password is rejected and current data is untouched; an undo copy is saved automatically.',
      'Login sessions are not included, so sign in once per account after importing. Without the password nobody can open the file.'
    ]
  },
  {
    title: 'Notifications',
    steps: [
      'An account needing approval shows a Windows notification with Allow, Always allow, and Deny buttons, without opening the chat first.',
      'Finished work and unread replies appear as summary notifications you can expand for detail and swipe away.',
      'Notifications can be turned off in Settings. Working accounts are not put to sleep automatically.'
    ]
  },
  {
    title: 'Updates',
    steps: [
      'The version number shows under ⓘ, About.',
      'Check for updates in About looks for the latest release without sending any data.',
      'Install an update over the old version. Accounts, proxies, and settings are kept; no uninstall needed.'
    ]
  }
]

export function GuideModal({ onClose }: Props): JSX.Element {
  const { lang, t } = useI18n()
  const tabs = lang === 'en' ? TABS_EN : TABS_ID
  const [tab, setTab] = useState(0)

  useEffect(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') onClose()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  return (
    <div
      className="modal-overlay content-overlay"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose()
      }}
    >
      <div className="modal settings-modal" role="dialog" aria-modal="true" aria-label={t.guideTitle}>
        <div className="settings-head">
          <div className="modal-title">{t.guideTitle}</div>
          <button type="button" className="modal-close" title={t.close} aria-label={t.close} onClick={onClose}>
            ✕
          </button>
        </div>
        <div className="segmented" role="tablist" aria-label={t.guideTitle}>
          {tabs.map((item, i) => (
            <button
              key={item.title}
              type="button"
              role="tab"
              aria-selected={tab === i}
              className={tab === i ? 'active' : ''}
              onClick={() => setTab(i)}
            >
              {item.title}
            </button>
          ))}
        </div>
        <div className="settings-body">
          <ol className="guide-steps">
            {tabs[tab].steps.map((step, i) => (
              <li key={i}>{step}</li>
            ))}
          </ol>
        </div>
        <div className="modal-actions">
          <button type="button" className="modal-btn primary" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  )
}
