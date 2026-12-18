import type { Language } from './types'

/** All user-facing strings. Kept flat and typed so both languages stay in sync. */
export type Dict = {
  // Sidebar
  menu: string
  menuTitle: string
  settings: string
  noAccounts: string
  addAccount: string
  adding: string
  proxyPool: string
  addProxy: string
  testProxy: string
  probing: string
  // Proxy pool table + import
  importBulk: string
  importPlaceholder: string
  importRun: string
  importAdded: (n: number) => string
  importRejected: (n: number) => string
  importDuplicates: (n: number) => string
  lineN: (n: number) => string
  poolEmpty: string
  removeProxy: string
  removeHeld: string
  removeMissing: string
  // Content area (Muse runs in its own windows until the tab port)
  contentHintAdd: string
  contentHintPick: string
  viewInWindow: string
  colHost: string
  colPort: string
  colScheme: string
  colCountry: string
  colStatus: string
  colUsed: string
  colProbe: string
  statusBebas: string
  statusDipegang: string
  statusMati: string
  statusTagSalah: string
  editTagHint: string
  tagAutoHint: string
  tagMismatchHint: (tag: string, seen: string) => string
  tagMismatch: (n: number) => string
  countryUnverified: string
  countryUnverifiedHint: (tag: string) => string
  deadHint: string
  failedHint: (n: number) => string
  filterCountry: string
  filterStatus: string
  searchHost: string
  all: string
  neverProbed: string
  closeImport: string
  probeOne: string
  probeAll: string
  probeCancel: string
  probeProgress: (done: number, total: number) => string
  probeOk: (n: number) => string
  probeFail: (n: number) => string
  failedCount: (n: number) => string
  // Add-account connection popup (proxy pool dropdown)
  connection: string
  viaProxy: string
  directConnection: string
  popupProxy: string
  popupDirect: string
  popupPickHint: string
  popupPoolEmpty: string
  popupLock: string
  popupLockHint: string
  popupCountry: string
  confirm: string
  nextWithoutProxy: string
  popupHeld: string
  lockLimit: string
  // Pool: who holds / locked
  colLock: string
  colHolder: string
  lockHint: string
  lockedByHint: (label: string, waktu: string) => string
  // Pool: JSON export / import
  jsonExport: string
  jsonExportHint: string
  jsonExported: (n: number, path: string) => string
  jsonImport: string
  jsonImportHint: string
  jsonBadFile: string
  // Header proxy chip / change IP
  changeIp: string
  changeIpNow: string
  reopenPopup: string
  changeIpFailed: string
  changeIpMissing: string
  chipDirect: string
  popupDirectBtn: string
  // Account card
  statusLoggedIn: string
  statusLoggedOut: string
  loggedIn: string
  loggedOut: string
  unreadTooltip: (n: number) => string
  rename: string
  openWindow: string
  removeAccount: string
  sleep: string
  wake: string
  asleepStatus: string
  removeTitle: (label: string) => string
  removeMessage: string
  removeConfirm: string
  cancel: string
  // Settings
  settingsTitle: string
  theme: string
  themeDark: string
  themeLight: string
  themeSystem: string
  language: string
  languageId: string
  languageEn: string
  notifications: string
  notificationsHint: string
  close: string
  about: string
  aboutDesc: string
  aboutRepo: string
  // Toolbar
  showSidebar: string
  hideSidebar: string
  back: string
  forward: string
  reload: string
  toggleSite: string
  splitView: string
  unsplitView: string
  openInSplit: string
  closePanel: string
  loading: string
  // Tabs
  closeTab: string
  newTab: string
  ctxReload: string
  ctxDuplicate: string
  ctxClose: string
  ctxCloseOthers: string
  ctxCloseRight: string
  // Updates
  updateReady: (v: string) => string
  updateDownloading: (p: number) => string
  updateAvailable: (v: string) => string
}

const id: Dict = {
  menu: 'Menu',
  menuTitle: 'Menu',
  settings: 'Pengaturan',
  noAccounts: 'Belum ada akun. Tambahkan akun pertama Anda.',
  addAccount: 'Tambah akun',
  adding: 'Menambah…',
  proxyPool: 'Proxy pool',
  addProxy: 'Tambah proxy',
  testProxy: 'Tes',
  probing: 'Menguji…',
  importBulk: 'Impor massal',
  importPlaceholder:
    'socks5://host:port:user:pass[:negara] atau host:port:skema[:user[:pass]][:negara] (satu per baris)',
  importRun: 'Impor',
  importAdded: (n) => `${n} entri ditambahkan`,
  importRejected: (n) => `${n} baris ditolak`,
  importDuplicates: (n) => `${n} host:port duplikat`,
  lineN: (n) => `Baris ${n}`,
  poolEmpty: 'Pool masih kosong. Tambahkan atau impor proxy.',
  removeProxy: 'Hapus proxy dari pool',
  removeHeld: 'Proxy masih dipakai atau dikunci akun. Lepas dulu dari akunnya.',
  removeMissing: 'Proxy sudah tidak ada di pool.',
  contentHintAdd: 'Tambah akun di kiri: Muse buka di jendela sendiri, dengan login dan proxy akun itu.',
  contentHintPick: 'Klik akun di kiri untuk membuka Muse-nya di jendela sendiri.',
  viewInWindow: 'Muse akun ini terbuka di jendelanya sendiri.',
  colHost: 'Host',
  colPort: 'Port',
  colScheme: 'Skema',
  colCountry: 'Negara',
  colStatus: 'Status',
  colUsed: 'Dipakai',
  colProbe: 'Probe terakhir',
  statusBebas: 'Bebas',
  statusDipegang: 'Dipegang',
  statusMati: 'Mati',
  statusTagSalah: 'Tag salah',
  editTagHint: 'Klik untuk ubah tag negara (2 huruf); kosongkan untuk deteksi otomatis.',
  tagAutoHint: 'Tag terdeteksi otomatis dari probe. Klik untuk mengunci manual.',
  tagMismatchHint: (tag, seen) => `Proxy jalan, tapi keluar lewat ${seen}, bukan ${tag}.`,
  tagMismatch: (n) => `${n} tag beda`,
  countryUnverified: 'negara belum terverifikasi',
  countryUnverifiedHint: (tag) => `Proxy jalan, tapi layanan cek IP tidak memberi negara — tag ${tag} dipakai apa adanya.`,
  deadHint: 'Mati: gagal 3x berturut.',
  failedHint: (n) => `${n} gagal berturut-turut; mati setelah 3.`,
  filterCountry: 'Negara',
  filterStatus: 'Status',
  searchHost: 'Cari host…',
  all: 'Semua',
  neverProbed: 'Belum pernah diprobe',
  closeImport: 'Tutup impor',
  probeOne: 'Probe entri ini',
  probeAll: 'Probe semua',
  probeCancel: 'Batal',
  probeProgress: (done, total) => `${done}/${total}`,
  probeOk: (n) => `${n} berhasil`,
  probeFail: (n) => `${n} gagal`,
  failedCount: (n) => `gagal ${n}x`,
  connection: 'Koneksi',
  viaProxy: 'lewat proxy pool',
  directConnection: 'langsung (tanpa proxy)',
  popupProxy: 'Proxy',
  popupDirect: 'Tanpa proxy (langsung)',
  popupPickHint: 'Pilih proxy dari pool, lalu kunci bila akun ini harus tetap di IP itu.',
  popupPoolEmpty: 'Pool proxy masih kosong.\nTambahkan proxy di panel Proxy pool.',
  popupLock: 'Kunci IP',
  popupLockHint: 'Proxy terkunci untuk akun ini; tidak ditawarkan ke akun lain.',
  popupCountry: 'Negara',
  confirm: 'Konfirmasi',
  nextWithoutProxy: 'Lanjut tanpa proxy',
  popupHeld: 'Proxy ini sedang dipakai akun lain.',
  lockLimit: 'Sudah ada proxy yang dikunci di sesi ini. Buka kunci proxy itu dulu kalau ingin mengunci yang lain.',
  colLock: 'Kunci',
  colHolder: 'Dipakai akun',
  lockHint: 'Klik untuk mengunci / membuka kunci proxy ini.',
  lockedByHint: (label, waktu) => `Dikunci ke ${label} sejak ${waktu}.`,
  jsonExport: 'Export JSON',
  jsonExportHint: 'Simpan seluruh pool ke file JSON. Password ikut tersimpan apa adanya — jaga file ini.',
  jsonExported: (n, path) => `${n} proxy diekspor ke ${path}`,
  jsonImport: 'Import JSON',
  jsonImportHint: 'Gabungkan isi file JSON ke pool. Proxy masuk sebagai bebas dan belum di-probe.',
  jsonBadFile: 'File bukan JSON pool yang valid.',
  changeIp: 'Ganti IP',
  changeIpNow: 'Sekarang',
  reopenPopup: 'Buka popup koneksi lagi',
  changeIpFailed: 'Proxy baru tidak bisa dipakai. Akun tetap di proxy lama.',
  changeIpMissing: 'Proxy yang dipilih tidak ada lagi di pool.',
  chipDirect: 'Langsung',
  popupDirectBtn: 'Koneksi langsung',
  statusLoggedIn: 'Terhubung',
  statusLoggedOut: 'Belum terhubung',
  loggedIn: 'Terhubung',
  loggedOut: 'Belum terhubung',
  unreadTooltip: (n) => `${n} balasan baru`,
  rename: 'Ganti nama',
  openWindow: 'Buka di jendela baru',
  removeAccount: 'Hapus akun',
  sleep: 'Tidurkan akun (hemat RAM)',
  wake: 'Bangunkan akun',
  asleepStatus: 'Tidur',
  removeTitle: (label) => `Hapus akun "${label}"?`,
  removeMessage: 'Semua data login untuk akun ini akan dihapus permanen.',
  removeConfirm: 'Hapus',
  cancel: 'Batal',
  settingsTitle: 'Pengaturan',
  theme: 'Tema',
  themeDark: 'Gelap',
  themeLight: 'Terang',
  themeSystem: 'Sistem',
  language: 'Bahasa',
  languageId: 'Indonesia',
  languageEn: 'English',
  notifications: 'Notifikasi',
  notificationsHint: 'Muncul saat app di-minimize / di tray',
  close: 'Tutup',
  about: 'Tentang',
  aboutDesc: 'Aplikasi desktop multi-akun untuk Muse (Meta), dengan sesi terpisah per akun.',
  aboutRepo: 'Buka repositori',
  showSidebar: 'Tampilkan sidebar',
  hideSidebar: 'Sembunyikan sidebar',
  back: 'Kembali',
  forward: 'Maju',
  reload: 'Muat ulang',
  toggleSite: 'Ganti muse.ai / meta.ai',
  splitView: 'Split panel',
  unsplitView: 'Tutup split',
  openInSplit: 'Buka di panel kanan',
  closePanel: 'Tutup panel',
  loading: 'Memuat…',
  closeTab: 'Tutup tab',
  newTab: 'Tab baru',
  ctxReload: 'Muat ulang',
  ctxDuplicate: 'Duplikat tab',
  ctxClose: 'Tutup tab',
  ctxCloseOthers: 'Tutup tab lain',
  ctxCloseRight: 'Tutup tab di kanan',
  updateReady: (v) => `Pembaruan ${v} siap — mulai ulang`,
  updateDownloading: (p) => `Mengunduh pembaruan… ${p}%`,
  updateAvailable: (v) => `Pembaruan ${v} tersedia…`
}

const en: Dict = {
  menu: 'Menu',
  menuTitle: 'Menu',
  settings: 'Settings',
  noAccounts: 'No accounts yet. Add your first account.',
  addAccount: 'Add account',
  adding: 'Adding…',
  proxyPool: 'Proxy pool',
  addProxy: 'Add proxy',
  testProxy: 'Test',
  probing: 'Testing…',
  importBulk: 'Bulk import',
  importPlaceholder:
    'socks5://host:port:user:pass[:country] or host:port:scheme[:user[:pass]][:country] (one per line)',
  importRun: 'Import',
  importAdded: (n) => `${n} ${n === 1 ? 'entry' : 'entries'} added`,
  importRejected: (n) => `${n} ${n === 1 ? 'line' : 'lines'} rejected`,
  importDuplicates: (n) => `${n} duplicate host:port`,
  lineN: (n) => `Line ${n}`,
  poolEmpty: 'Pool is empty. Add or import proxies.',
  removeProxy: 'Remove proxy from pool',
  removeHeld: 'This proxy is still used or locked by an account. Release it there first.',
  removeMissing: 'That proxy is no longer in the pool.',
  contentHintAdd: "Add an account on the left: Muse opens in its own window, with that account's login and proxy.",
  contentHintPick: 'Click an account on the left to open its Muse in its own window.',
  viewInWindow: "This account's Muse is open in its own window.",
  colHost: 'Host',
  colPort: 'Port',
  colScheme: 'Scheme',
  colCountry: 'Country',
  colStatus: 'Status',
  colUsed: 'Used by',
  colProbe: 'Last probe',
  statusBebas: 'Free',
  statusDipegang: 'Held',
  statusMati: 'Dead',
  statusTagSalah: 'Bad tag',
  editTagHint: 'Click to edit the country tag (2 letters); leave empty for auto-detect.',
  tagAutoHint: 'Tag auto-detected by the probe. Click to pin it manually.',
  tagMismatchHint: (tag, seen) => `Proxy works, but exits through ${seen}, not ${tag}.`,
  tagMismatch: (n) => `${n} bad tag`,
  countryUnverified: 'country unverified',
  countryUnverifiedHint: (tag) => `Proxy works, but the IP service gave no country — the ${tag} tag is used as is.`,
  deadHint: 'Dead: failed 3x in a row.',
  failedHint: (n) => `${n} consecutive failures; dead after 3.`,
  filterCountry: 'Country',
  filterStatus: 'Status',
  searchHost: 'Search host…',
  all: 'All',
  neverProbed: 'Never probed',
  closeImport: 'Close import',
  probeOne: 'Probe this entry',
  probeAll: 'Probe all',
  probeCancel: 'Cancel',
  probeProgress: (done, total) => `${done}/${total}`,
  probeOk: (n) => `${n} ok`,
  probeFail: (n) => `${n} failed`,
  failedCount: (n) => `failed ${n}x`,
  connection: 'Connection',
  viaProxy: 'through a pool proxy',
  directConnection: 'direct (no proxy)',
  popupProxy: 'Proxy',
  popupDirect: 'No proxy (direct)',
  popupPickHint: 'Pick a proxy from the pool, then lock it if this account must keep that IP.',
  popupPoolEmpty: 'The proxy pool is still empty.\nAdd proxies in the Proxy pool panel.',
  popupLock: 'Lock IP',
  popupLockHint: 'Proxy locked to this account; not offered to other accounts.',
  popupCountry: 'Country',
  confirm: 'Confirm',
  nextWithoutProxy: 'Next without proxy',
  popupHeld: 'This proxy is used by another account.',
  lockLimit: 'A proxy is already locked in this session. Unlock it first to lock another one.',
  colLock: 'Lock',
  colHolder: 'Used by account',
  lockHint: 'Click to lock / unlock this proxy.',
  lockedByHint: (label, waktu) => `Locked to ${label} since ${waktu}.`,
  jsonExport: 'Export JSON',
  jsonExportHint: 'Save the whole pool to a JSON file. Passwords are stored in plain text — keep this file safe.',
  jsonExported: (n, path) => `${n} proxies exported to ${path}`,
  jsonImport: 'Import JSON',
  jsonImportHint: 'Merge a JSON file into the pool. Proxies arrive free and unprobed.',
  jsonBadFile: 'That file is not a valid proxy pool JSON.',
  changeIp: 'Change IP',
  changeIpNow: 'Now',
  reopenPopup: 'Open the connection popup again',
  changeIpFailed: 'The new proxy could not be used. The account stays on its old proxy.',
  changeIpMissing: 'That proxy is no longer in the pool.',
  chipDirect: 'Direct',
  popupDirectBtn: 'Direct connection',
  statusLoggedIn: 'Connected',
  statusLoggedOut: 'Not connected',
  loggedIn: 'Connected',
  loggedOut: 'Not connected',
  unreadTooltip: (n) => `${n} new ${n === 1 ? 'reply' : 'replies'}`,
  rename: 'Rename',
  openWindow: 'Open in new window',
  removeAccount: 'Delete account',
  sleep: 'Put account to sleep (save RAM)',
  wake: 'Wake account',
  asleepStatus: 'Asleep',
  removeTitle: (label) => `Delete account "${label}"?`,
  removeMessage: 'All login data for this account will be permanently deleted.',
  removeConfirm: 'Delete',
  cancel: 'Cancel',
  settingsTitle: 'Settings',
  theme: 'Theme',
  themeDark: 'Dark',
  themeLight: 'Light',
  themeSystem: 'System',
  language: 'Language',
  languageId: 'Indonesian',
  languageEn: 'English',
  notifications: 'Notifications',
  notificationsHint: 'Shown when the app is minimized / in the tray',
  close: 'Close',
  about: 'About',
  aboutDesc: 'A multi-account desktop app for Muse (Meta), with a separate session per account.',
  aboutRepo: 'Open repository',
  showSidebar: 'Show sidebar',
  hideSidebar: 'Hide sidebar',
  back: 'Back',
  forward: 'Forward',
  reload: 'Reload',
  toggleSite: 'Switch muse.ai / meta.ai',
  splitView: 'Split view',
  unsplitView: 'Close split',
  openInSplit: 'Open in right panel',
  closePanel: 'Close panel',
  loading: 'Loading…',
  closeTab: 'Close tab',
  newTab: 'New tab',
  ctxReload: 'Reload',
  ctxDuplicate: 'Duplicate tab',
  ctxClose: 'Close tab',
  ctxCloseOthers: 'Close other tabs',
  ctxCloseRight: 'Close tabs to the right',
  updateReady: (v) => `Update ${v} ready — restart`,
  updateDownloading: (p) => `Downloading update… ${p}%`,
  updateAvailable: (v) => `Update ${v} available…`
}

export const DICTS: Record<Language, Dict> = { id, en }

export function getDict(lang: Language): Dict {
  return DICTS[lang] ?? id
}

