import { useEffect, useState } from 'react'
import { useI18n } from '../I18nContext'

type Props = { onClose: () => void }

const TABS_ID: { title: string; steps: string[] }[] = [
  {
    title: 'Cara pakai',
    steps: [
      'Tambah akun lewat tombol + di sidebar, lalu login Muse di jendela akun itu. Tiap akun punya sesi sendiri, tidak bocor antar akun.',
      'Ketuk akun untuk membukanya, ketuk lagi akun lain untuk pindah. Menutup jendela utama hanya menyembunyikan ke tray, pekerjaan tidak terjeda; keluar penuh dari menu tray.',
      'Tombol Kembali ke Muse di kepala selalu pulang ke halaman utama muse.ai bila nyangkut di halaman lain seperti GitHub.',
      'Strip akun bisa digulir dengan panah atau roda mouse; panah hanya menggulir, pindah akun tetap ketuk akunnya.'
    ]
  },
  {
    title: 'Proxy & Monitoring',
    steps: [
      'Menu + Proxy: tempel API key Webshare, 10 proxy grup itu muncul dan bisa dipilih per akun. Kuota 1 GB dibagi satu grup 10 proxy, bukan per proxy.',
      'Monitoring menampilkan sisa kuota resmi Webshare dan tanggal kembali penuh, termasuk pemakaian di luar MuseRoom.',
      'Akun bisa memakai Proxy, VPS, atau jaringan PC langsung. Ganti jalur dari panel akun; zona waktu dan bahasa mengikuti negara jalur itu, bisa diatur manual per akun.'
    ]
  },
  {
    title: 'Cadangan HP/PC',
    steps: [
      'Menu Cadangan: Ekspor .mrbak membuat satu berkas terenkripsi kata sandi buatanmu. Berkas yang sama bisa diimpor di MuseRoom Android, dan cadangan dari HP bisa diimpor di sini.',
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
      'Nomor versi tampil di kepala aplikasi dan di Pengaturan, bagian Tentang.',
      'Tombol Cek update di Tentang memeriksa rilis terbaru tanpa mengirim data apa pun.',
      'Bila ada update, unduh installernya dan pasang menimpa versi lama. Data akun, proxy, dan pengaturan tetap, tidak perlu uninstall.'
    ]
  }
]

const TABS_EN: { title: string; steps: string[] }[] = [
  {
    title: 'How to use',
    steps: [
      'Add an account with the + button in the sidebar, then sign in to Muse in that account window. Each account has its own session.',
      'Click an account to open it. Closing the main window only hides it to the tray; work is not paused. Quit fully from the tray menu.',
      'The Back to Muse button in the header always returns to muse.ai if you get stuck on another page such as GitHub.',
      'The account strip scrolls with arrows or the mouse wheel; arrows only scroll, click an account to switch.'
    ]
  },
  {
    title: 'Proxy & Monitoring',
    steps: [
      '+ Proxy menu: paste a Webshare API key and that group of 10 proxies appears for per-account selection. The 1 GB quota is shared by the whole group.',
      'Monitoring shows the official Webshare quota left and reset date, including usage outside MuseRoom.',
      'An account can use a Proxy, a VPS, or the PC network directly. Timezone and language follow the route country and can be set manually per account.'
    ]
  },
  {
    title: 'Phone/PC backup',
    steps: [
      'Backup menu: Export .mrbak creates one password-encrypted file. The same file imports in MuseRoom Android, and a phone backup imports here.',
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
      'The version number shows in the app header and in Settings, About section.',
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
