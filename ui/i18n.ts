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
  reconnectTitle: string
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
  // Pool: remove proxy (used in ProxyPoolPanel)
  removeProxy: string
  removeHeld: string
  removeMissing: string
  colGroup: string
  groupManual: string
  groupStale: string
  filterGroup: string
  searchPool: string
  sortMode: string
  sortManual: string
  sortProbe: string
  moveUp: string
  moveDown: string
  reorderFilteredHint: string
  removeProxyConfirm: string
  // Pool: view in window
  viewInWindow: string
  // Pool: JSON export / import
  jsonExport: string
  jsonExportHint: string
  jsonExported: (n: number, path: string) => string
  jsonImport: string
  jsonImportHint: string
  jsonBadFile: string
  importTooLarge: string
  // Header proxy chip / change IP
  changeIp: string
  changeIpNow: string
  reopenPopup: string
  changeIpFailed: string
  changeIpMissing: string
  chipDirect: string
  popupDirectBtn: string
  // VPS route block inside the connection / Change IP popups
  changeVpsSelect: string
  changeVpsNone: string
  changeVpsWins: string
  changeVpsConnect: string
  vpsRouteLabel: string
  nextWithoutProxyVps: string
  connect: string
  connectBusy: string
  changeIpConnectingVps: (name: string) => string
  changeIpApplying: string
  popupProxyOff: string
  popupProxyOffHint: string
  routeCheckTitle: string
  routeCheckSub: string
  routeCheckChecking: string
  routeCheckIp: string
  routeCheckLocation: string
  routeCheckTimezone: string
  routeCheckRoute: string
  routeCheckRouteVps: string
  routeCheckRouteProxy: string
  routeCheckRouteDirect: string
  routeCheckPcClock: string
  routeCheckRetry: string
  routeCheckOpen: string
  routeCheckViewRoute: string
  routeCheckBack: string
  routeCheckError: string
  routeCheckFailed: string
  routeCheckTimezoneHint: string
  changeVpsOff: string
  changeVpsEmpty: string
  changeVpsPick: string
  changeVpsAssign: string
  changeVpsRelease: string
  changeVpsAssigned: string
  changeVpsReleased: string
  changeVpsLock: string
  changeVpsLockHint: string
  changeVpsHeld: string
  changeVpsLockedElsewhere: string
  changeVpsStatusFree: string
  changeVpsStatusUsed: string
  changeVpsStatusLocked: string
  changeVpsSharedLockBlocked: string
  vpsColUsage: string
  vpsColLock: string
  vpsLockHint: string
  vpsLockedByHint: (label: string, waktu: string) => string
  vpsUnlockHint: string
  vpsSharedHint: string
  vpsUsedByNone: string
  vpsConnectHint: string
  vpsProfile: string
  vpsAssignTitle: string
  vpsNoProfilesShort: string
  vpsRequiredAccountHint: string
  // Per-account "world time" timezone
  tzLabel: string
  tzAuto: string
  tzPcClock: string
  tzHint: string
  tzCard: string
  tzAutoShort: string
  vpsCountry: string
  vpsCountryPlaceholder: string
  vpsCountryHint: string
  vpsCountryShort: string
  tzSaved: string
  localeLabel: string
  localeAuto: string
  localeSaved: string
  stripScrollLeft: string
  stripScrollRight: string
  tzSourceVps: string
  tzSourceProxy: string
  tzSourcePc: string
  tzSourceCurrent: string
  tzSourceNoCountry: string
  vpsCountryAutoHint: string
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
  removeFailed: string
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
  autostart: string
  autostartHint: string
  close: string
  about: string
  aboutDesc: string
  aboutRepo: string
  backupTitle: string
  backupDesc: string
  backupCreate: string
  backupRestore: string
  backupUndo: string
  backupPassword: string
  backupPasswordConfirm: string
  backupPasswordRestore: string
  backupPickedFile: (name: string) => string
  backupPickAnother: string
  backupCreateTitle: string
  backupRestoreTitle: string
  backupPasswordPlaceholder: string
  backupPasswordHint: string
  backupPasswordShort: string
  backupPasswordMismatch: string
  backupCreated: (accounts: number, proxies: number, profiles: number, path: string) => string
  backupRestored: (accounts: number, proxies: number, profiles: number) => string
  backupUndone: string
  backupCanceled: string
  backupConfirmTitle: string
  backupConfirmRestore: string
  backupConfirmUndo: string
  backupConfirmCreate: string
  backupNoteRestore: string
  backupNoteUndo: string
  mrbakDesc: string
  mrbakExport: string
  mrbakImport: string
  mrbakExportTitle: string
  mrbakImportTitle: string
  mrbakConfirmExport: string
  mrbakConfirmImport: string
  mrbakReplace: string
  mrbakReplaceHint: string
  mrbakExported: (accounts: number, proxies: number, path: string) => string
  mrbakImported: (accounts: number, proxies: number) => string
  guideTitle: string
  guideOpen: string
  updateCheck: string
  updateChecking: string
  updateLatest: (version: string) => string
  updateAvailableText: (version: string) => string
  updateNone: string
  updateOpen: string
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
  // "Wajib lewat VPS" banner
  vpsRequiredBanner: (name: string) => string
  vpsConnectNow: string
  vpsConnecting: string
  vpsFailed: string
  vpsNoProfile: string
  // VPS screen
  vpsTitle: string
  vpsAdd: string
  vpsAddTitle: string
  vpsEditTitle: string
  vpsEdit: string
  vpsEmpty: string
  vpsColName: string
  vpsColUser: string
  vpsActions: string
  // Impor Webshare (fitur #2)
  vpsWebshare: string
  vpsWebshareTitle: string
  vpsWebshareApiKey: string
  vpsWebshareApiKeyPlaceholder: string
  vpsWebshareApiKeyHint: string
  vpsWebshareCountry: string
  vpsWebshareCountryPlaceholder: string
  vpsWebshareCountryHint: string
  vpsWebshareGetKey: string
  vpsWebshareRun: string
  vpsWebshareRunning: string
  vpsWebshareHint: string
  vpsWebshareAdded: string
  vpsNewProfile: string
  vpsThisDevice: string
  vpsTunnelNode: string
  vpsOnline: string
  vpsOff: string
  vpsActiveBanner: string
  vpsName: string
  vpsNamePlaceholder: string
  vpsNameAutoPlaceholder: string
  vpsMode: string
  vpsModeSsh: string
  vpsModeSocks: string
  vpsModeHttp: string
  vpsModeVless: string
  vpsModeVmess: string
  vpsLinkLabel: (mode: string) => string
  vpsLinkPlaceholderVless: string
  vpsLinkPlaceholderVmess: string
  vpsLinkStoredPlaceholder: string
  vpsLinkHintVless: string
  vpsLinkHintVmess: string
  vpsImportLinkFile: (mode: string) => string
  vpsClearLink: (mode: string) => string
  vpsLinkImported: string
  vpsHost: string
  vpsPort: string
  vpsUser: string
  vpsProxyUser: string
  vpsAuth: string
  vpsAuthPassword: string
  vpsAuthKey: string
  vpsAuthAgent: string
  vpsKeyFile: string
  vpsBrowse: string
  vpsPassword: string
  vpsProxySecret: string
  vpsSecretPlaceholder: string
  vpsSecretStoredPlaceholder: string
  vpsShow: string
  vpsHide: string
  vpsClearSecret: string
  vpsLocalPort: string
  vpsLocalPortHint: string
  vpsRequired: string
  vpsRequiredHint: string
  vpsAutoConnect: string
  vpsAutoConnectHint: string
  vpsSave: string
  vpsTestExitIp: string
  vpsNeedOnline: string
  vpsDisconnect: string
  vpsReconnect: string
  vpsDisconnectFirst: string
  vpsError: string
  vpsCleared: string
  vpsClear: string
  vpsClearHint: string
  vpsClearConfirmTitle: string
  vpsClearConfirmMessage: string
  vpsClearSecretHint: string
  vpsDelete: string
  vpsDeleteProfile: string
  vpsConnect: string
  vpsSaved: string
  vpsDeleted: string
  vpsSecretCleared: string
  vpsExitIp: string
  vpsExitIpFailed: string
  vpsExitChecking: string
  vpsTestConnect: string
  vpsTestingConnect: string
  vpsConnectOk: string
  vpsConnectFailed: string
  vpsDeleteConfirmTitle: (name: string) => string
  vpsDeleteConfirmMessage: string
  vpsClearSecretConfirmTitle: string
  vpsClearSecretConfirmMessage: string
  // SSH host-key dialog
  sshAuthTitle: string
  sshAuthHint: string
  sshHost: string
  sshFingerprint: string
  sshTrust: string
  vpsChipActive: string
  // Slot akun (fitur #3)
  slotTitle: string
  navDashboard: string
  slotSearchPlaceholder: string
  slotFilterStatus: string
  slotViewMode: string
  slotViewGrid: string
  slotViewList: string
  slotNoMatch: string
  slotStatusAktif: string
  slotStatusWaitlist: string
  slotStatusNotLoggedIn: string
  slotStatusAutoBtn: string
  slotFocal: string
  slotFocalTitle: string
  slotFocalHintOn: string
  slotFocalHintOff: string
  slotFocalOn: (label: string) => string
  slotFocalOff: string
  slotFocalOnLabel: string
  slotFocalOffLabel: string
  slotViaProxy: string
  slotViaDirect: string
  slotViaVps: string
  slotPhoto: string
  slotPhotoPick: string
  slotPhotoReplace: string
  slotPhotoRemove: string
  slotPhotoHint: string
  slotPhotoSaved: string
  slotPhotoRemoved: string
  slotPhotoInvalid: string
  slotName: string
  slotNameSaved: string
  slotEmail: string
  slotEmailPlaceholder: string
  slotEmailHint: string
  slotEmailSaved: string
  slotEmailInvalid: string
  slotEmailTaken: (name: string, slot: string) => string
  slotEmailAlias: (name: string, slot: string) => string
  slotEmailOpenSlot: string
  slotAvatarColor: string
  slotColorNames: Record<string, string>
  slotManualStatus: string
  slotStatusSaved: string
  slotStatusAuto: string
  slotMarkLogin: string
  slotMarkLogout: string
  slotMarkedLoggedIn: string
  slotMarkedLoggedOut: string
  slotDetailTitle: string
  slotDetailShortcut: string
  renameHint: string
  slotLastActivity: string
  slotBgMonitor: string
  slotBgMonitorHint: string
  slotSortName: string
  slotSortUsage: string
  slotSortLabel: string
  usageTitle: string
  usageRefresh: string
  usageRefreshing: string
  usageEmpty: string
  usageResets: string
  usageUpdated: (time: string) => string
  usageRefreshed: (n: number) => string
  usageTokensLeft: string
  usageExhausted: string
  slotSessionStatus: string
  slotLastOpened: string
  slotVpsRoute: string
  slotVpsRouteAuto: string
  slotPoolRoute: string
  slotOpen: string
  slotDelete: string
  slotDeleteBlocked: string
  slotPageOf: (page: number, total: number) => string
  slotTotal: (n: number) => string
  // Monitor sesi (fitur #4)
  monitorTitle: string
  monitorSearchPlaceholder: string
  monitorFilterAll: string
  monitorFilterFocal: string
  monitorFilterLogin: string
  monitorOrderActivity: string
  monitorActivityHint: string
  monitorColAccount: string
  monitorColStatus: string
  monitorColActivity: string
  monitorColLastOpened: string
  monitorColActions: string
  monitorMonitor: string
  monitorDetail: string
  monitorEmpty: string
  monitorNoMatch: string
  monitorTotal: (n: number) => string
  monitorPageOf: (page: number, total: number) => string
  prevPage: string
  nextPage: string
  // Tab Skill (katalog prompt)
  skillTitle: string
  skillHeading: string
  skillIntro: string
  skillSteps: string[]
  skillNote: string
  skillCopyAll: string
  skillCopy: string
  skillCopied: (name: string) => string
  skillCopiedAll: (title: string) => string
  skillCopyFail: string
  skillAllTitle: (title: string) => string
  skillAllHint: (n: number) => string
  skillToolsTitle: string
  skillToolsAbout: string
  skillCopyLink: string
  skillLinkCopied: (name: string) => string
  skillPrompt: (links: string[]) => string
  skillGroups: SkillGroup[]
  skillTools: SkillTool[]
  // Skill Library: skill buatan pengguna
  skillMineTitle: string
  skillMineEmpty: string
  skillAdd: string
  skillNewTitle: string
  skillEditTitle: string
  skillName: string
  skillNamePlaceholder: string
  skillDescLabel: string
  skillDescPlaceholder: string
  skillContentLabel: string
  skillContentPlaceholder: string
  skillSave: string
  skillEdit: string
  skillDelete: string
  skillSaved: (name: string) => string
  skillDeleted: (name: string) => string
  skillSaveFail: string
  skillRequired: string
  skillSearchPlaceholder: string
  skillSearchEmpty: string
  skillImport: string
  skillImportHint: string
  skillExport: string
  skillExportHint: string
  skillImported: (n: number) => string
  skillExported: (n: number, path: string) => string
  skillImportFail: string
  skillSend: string
  skillSendAll: string
  skillSendPickTitle: string
  skillSendSearch: string
  skillSendNoMatch: string
  skillSendEmpty: string
  skillSendDisabledAsleep: string
  skillSendDisabledNotLoggedIn: string
  skillSendFail: string
  // Kelompok kuota Webshare (fork 0.5.0)
  quotaLockAccount: string
  quotaLockPickAccount: string
  quotaLockDone: (account: string, proxy: string) => string
  quotaLockAllUsed: string
  quotaLockOverwrite: string
  quotaLockShare: string
  quotaLockFailed: (reason: string) => string
  quotaNeedsKey: string
  quotaRekey: string
  quotaLastSynced: string
  quotaDegraded: string
  quotaRename: string
  quotaRenameSave: string
  quotaRenameCancel: string
  quotaRenameLabel: string
  mcpTitle: string
  mcpExplain: string
  mcpBuiltin: string
  mcpName: string
  mcpUrl: string
  mcpUrlInvalid: string
  mcpUrlHttps: string
  mcpUrlLocal: string
  mcpAuth: string
  mcpAuthOauth: string
  mcpAuthKey: string
  mcpAuthNone: string
  mcpAccount: string
  mcpPaste: string
  mcpAfterPaste: string
  mcpPasted: string
  linkOpenedExternal: (host: string) => string
  linkOpenFailed: (host: string) => string
}

/** One skill inside a catalog group; `id` is the folder name in the repo. */
export type SkillItem = {
  id: string
  name: string
  desc: string
}

/** A prompt-catalog group (e.g. YouTube, Anti-slop). */
export type SkillGroup = {
  id: string
  title: string
  about: string
  by: string
  /** Raw GitHub base URL of the `skills/` folder. */
  baseUrl: string
  /** Core skill that is always included together with every other item. */
  coreId?: string
  items: SkillItem[]
}

/** A desktop helper program linked from the Skill tab (not a Muse skill). */
export type SkillTool = {
  name: string
  url: string
  desc: string
}


const id: Dict = {
  menu: 'Menu',
  menuTitle: 'Menu',
  settings: 'Pengaturan',
  noAccounts: 'Belum ada akun. Tambahkan akun pertama Anda.',
  addAccount: 'Tambah akun',
  adding: 'Menambah…',
  proxyPool: '+ Proxy',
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
  colGroup: 'Kelompok',
  groupManual: 'Manual',
  groupStale: 'diganti',
  filterGroup: 'Kelompok',
  searchPool: 'Cari host, akun, kelompok…',
  sortMode: 'Urutan',
  sortManual: 'Manual',
  sortProbe: 'Probe terakhir',
  moveUp: 'Naikkan baris',
  moveDown: 'Turunkan baris',
  reorderFilteredHint: 'Kosongkan filter/pencarian dulu untuk mengatur urutan.',
  removeProxyConfirm: 'Hapus',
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
  reconnectTitle: 'Sambungkan ulang akun',
  viaProxy: 'lewat pool proxy',
  directConnection: 'langsung (tanpa proxy)',
  popupProxy: 'Proxy',
  popupDirect: 'Tanpa proxy (langsung)',
  popupPickHint: 'Pilih proxy dari pool, lalu kunci bila akun ini harus tetap di IP itu.',
  popupPoolEmpty: 'Pool proxy masih kosong.\nTambahkan proxy di panel Pool proxy.',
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
  importTooLarge: 'File terlalu besar (maksimal 5 MB).',
  changeIp: 'Ganti IP',
  changeIpNow: 'Sekarang',
  reopenPopup: 'Buka popup koneksi lagi',
  changeIpFailed: 'Proxy baru tidak bisa dipakai. Akun tetap di proxy lama.',
  changeIpMissing: 'Proxy yang dipilih tidak ada lagi di pool.',
  chipDirect: 'Langsung',
  popupDirectBtn: 'Koneksi langsung',
  changeVpsSelect: 'VPS untuk akun ini',
  changeVpsNone: 'Tanpa VPS (pool proxy / langsung)',
  changeVpsWins: 'Akun ini keluar lewat VPS saat tunnel profilnya tersambung; kalau belum, akun memakai pool proxy / koneksi langsung.',
  changeVpsConnect: 'Sambungkan VPS',
  vpsRouteLabel: 'Rute VPS',
  nextWithoutProxyVps: 'Lanjut tanpa proxy/VPS',
  connect: 'Connect',
  connectBusy: 'Menghubungkan...',
  changeIpConnectingVps: (name) => `Menyambungkan VPS ${name}...`,
  changeIpApplying: 'Mengganti IP dan mengecek koneksi...',
  popupProxyOff: 'Koneksi langsung (tanpa proxy)',
  popupProxyOffHint: 'Toggle proxy mati: akun ini tidak memakai pool proxy.',
  routeCheckTitle: 'Cek koneksi sebelum buka Muse',
  routeCheckSub: 'Konfirmasi IP keluar, lokasi, dan zona waktu akun ini:',
  routeCheckChecking: 'Mengecek IP keluar, lokasi, dan zona waktu lewat rute akun...',
  routeCheckIp: 'IP keluar',
  routeCheckLocation: 'Lokasi',
  routeCheckTimezone: 'Zona waktu',
  routeCheckRoute: 'Rute',
  routeCheckRouteVps: 'VPS',
  routeCheckRouteProxy: 'Pool proxy',
  routeCheckRouteDirect: 'Langsung (direct)',
  routeCheckPcClock: 'Jam PC ini (belum ada negara rute)',
  routeCheckRetry: 'Cek ulang',
  routeCheckOpen: 'Buka Muse',
  routeCheckViewRoute: 'Cek / ganti rute',
  routeCheckBack: 'Kembali',
  routeCheckError: 'Gagal mengecek IP keluar lewat rute ini. Coba cek ulang atau ganti rute.',
  routeCheckFailed: 'Gagal mengecek rute',
  routeCheckTimezoneHint: 'Zona waktu yang dipakai halaman Muse akun ini.',
  changeVpsOff: 'Belum tersambung - akun ini memakai pool proxy / koneksi langsung.',
  changeVpsEmpty: 'Belum ada profil VPS. Tambahkan di panel VPS.',
  changeVpsPick: 'Pilih profil VPS dulu untuk menyambungkan.',
  changeVpsAssign: 'Terapkan VPS',
  changeVpsRelease: 'Lepas VPS',
  changeVpsAssigned: 'VPS akun diperbarui.',
  changeVpsReleased: 'VPS dilepas dari akun ini.',
  changeVpsLock: 'Kunci VPS ke akun ini',
  changeVpsLockHint: 'Kalau dikunci, akun lain tidak bisa memakai VPS ini.',
  changeVpsHeld: 'VPS ini dikunci untuk akun lain.',
  changeVpsLockedElsewhere: 'dikunci akun lain',
  changeVpsStatusFree: 'Bebas dipakai akun mana pun',
  changeVpsStatusUsed: 'Dipakai akun lain (tetap bisa dipakai bersama)',
  changeVpsStatusLocked: 'Dikunci untuk akun ini',
  changeVpsSharedLockBlocked: 'VPS ini sedang dipakai akun lain. Lepas dulu untuk mengunci.',
  vpsColUsage: 'Dipakai',
  vpsColLock: 'Kunci',
  vpsLockHint: 'Kunci VPS ini ke satu akun.',
  vpsLockedByHint: (label, waktu) => `Dikunci untuk ${label} sejak ${waktu}.`,
  vpsUnlockHint: 'Buka kunci VPS ini.',
  vpsSharedHint: 'Dipakai lebih dari satu akun - lepas dari akun lain dulu untuk mengunci.',
  vpsUsedByNone: 'Belum dipakai',
  vpsConnectHint: 'Sambungkan tunnel profil VPS ini',
  vpsProfile: 'Profil VPS',
  vpsAssignTitle: 'Jalur VPS akun',
  vpsNoProfilesShort: 'Belum ada profil VPS',
  vpsRequiredAccountHint: 'Blokir akun ini saat tunnel VPS-nya belum tersambung.',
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
  removeFailed: 'Gagal menghapus akun.',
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
  autostart: 'Jalankan otomatis saat Windows menyala',
  autostartHint: 'MuseRoom terbuka sendiri saat login ke Windows.',
  close: 'Tutup',
  about: 'Tentang',
  aboutDesc: 'Aplikasi desktop multi-akun untuk Muse (Meta), dengan sesi terpisah per akun.',
  aboutRepo: 'Buka repositori',
  backupTitle: 'Backup & restore',
  backupDesc: 'Semua data (akun, pool proxy + password, profil VPS + secret/link, private key SSH, known_hosts, pengaturan) dikunci password di satu file .musecorebackup.',
  backupCreate: 'Buat backup',
  backupRestore: 'Pulihkan dari backup',
  backupUndo: 'Batalkan restore terakhir',
  backupPassword: 'Password backup',
  backupPasswordConfirm: 'Ulangi password backup',
  backupPasswordRestore: 'Password file backup',
  backupPickedFile: (name) => `File dipilih: ${name}`,
  backupPickAnother: 'Pilih file lain',
  backupCreateTitle: 'Buat file backup baru',
  backupRestoreTitle: 'Pulihkan dari file backup',
  backupPasswordPlaceholder: 'Minimal 8 karakter',
  backupPasswordHint: 'Password ini tidak disimpan di mana pun. Tanpa password yang sama, file backup tidak bisa dibuka.',
  backupPasswordShort: 'Password minimal 8 karakter.',
  backupPasswordMismatch: 'Konfirmasi password tidak sama.',
  backupCreated: (accounts, proxies, profiles, path) =>
    `Backup tersimpan (${accounts} akun, ${proxies} proxy, ${profiles} profil VPS): ${path}`,
  backupRestored: (accounts, proxies, profiles) =>
    `Backup dipulihkan: ${accounts} akun, ${proxies} proxy, ${profiles} profil VPS.`,
  backupUndone: 'Restore terakhir dibatalkan.',
  backupCanceled: 'Dibatalkan.',
  backupConfirmTitle: 'Konfirmasi backup',
  backupConfirmRestore:
    'Data saat ini akan diganti isi backup. Salinan undo otomatis disimpan dan bisa dikembalikan lewat "Batalkan restore terakhir".',
  backupConfirmUndo: 'Kembalikan data ke kondisi sebelum restore terakhir?',
  backupConfirmCreate: 'Buat file backup terenkripsi dengan password ini?',
  backupNoteRestore: 'Perhatian: data saat ini diganti, tunnel VPS diputus, dan akun dimuat ulang.',
  backupNoteUndo: 'Hanya tersedia setelah restore; salinan undo disimpan sekali.',
  mrbakDesc: 'Cadangan seragam HP dan PC (.mrbak): ekspor di sini bisa diimpor di MuseRoom Android, dan sebaliknya. Sesi login tidak ikut; sesudah impor login tiap akun sekali.',
  mrbakExport: 'Ekspor .mrbak (HP/PC)',
  mrbakImport: 'Impor .mrbak (HP/PC)',
  mrbakExportTitle: 'Ekspor cadangan .mrbak',
  mrbakImportTitle: 'Impor cadangan .mrbak',
  mrbakConfirmExport: 'Buat berkas .mrbak terenkripsi kata sandi ini? Berkas yang sama bisa dibuka di HP dan PC.',
  mrbakConfirmImport: 'Impor isi cadangan ini? Gabung melewati akun bernama sama; salinan undo otomatis disimpan.',
  mrbakReplace: 'Ganti semua data',
  mrbakReplaceHint: 'Mati = gabung dengan data sekarang. Nyala = data sekarang diganti isi cadangan.',
  mrbakExported: (accounts, proxies, path) => `Cadangan .mrbak tersimpan (${accounts} akun, ${proxies} proxy): ${path}`,
  mrbakImported: (accounts, proxies) => `Cadangan .mrbak diimpor: ${accounts} akun baru, ${proxies} proxy baru. Login tiap akun sekali lagi.`,
  guideTitle: 'Panduan',
  guideOpen: 'Buka panduan',
  updateCheck: 'Cek update',
  updateChecking: 'Mengecek…',
  updateLatest: (version) => `Sudah versi terbaru (v${version}).`,
  updateAvailableText: (version) => `Update tersedia: v${version}. Unduh installernya lalu pasang menimpa, data tetap.`,
  updateNone: 'Belum ada rilis update yang diterbitkan.',
  updateOpen: 'Buka halaman unduh',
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
  updateAvailable: (v) => `Pembaruan ${v} tersedia…`,
  vpsRequiredBanner: (name) => `Mode wajib VPS aktif. Profil VPS: ${name}.`,
  vpsConnectNow: 'Sambungkan VPS',
  vpsConnecting: 'Menyambungkan VPS…',
  vpsFailed: 'Tunnel VPS gagal tersambung.',
  vpsNoProfile: 'Belum ada profil VPS terpilih.',
  vpsTitle: 'VPS',
  vpsAdd: 'Tambah VPS',
  vpsAddTitle: 'Tambah VPS',
  vpsEditTitle: 'Edit profil VPS',
  vpsEdit: 'Edit profil',
  vpsEmpty: 'Belum ada VPS. Tekan "Tambah VPS" untuk menambahkan profil.',
  vpsColName: 'Nama profil',
  vpsColUser: 'User',
  vpsActions: 'Aksi',
  vpsWebshare: 'Impor Webshare',
  vpsWebshareTitle: 'Impor proxy Webshare',
  vpsWebshareApiKey: 'API key Webshare',
  vpsWebshareApiKeyPlaceholder: 'Tempel API key dari dashboard Webshare',
  vpsWebshareApiKeyHint: 'API key hanya dipakai sekali untuk mengambil daftar proxy, tidak disimpan.',
  vpsWebshareCountry: 'Kode negara (opsional)',
  vpsWebshareCountryPlaceholder: 'mis. US — kosong = negara apa saja',
  vpsWebshareCountryHint: 'ISO 2 huruf. Kosong atau ZZ berarti proxy mana saja yang tersedia.',
  vpsWebshareGetKey: 'Ambil API key di dashboard Webshare',
  vpsWebshareRun: 'Impor proxy',
  vpsWebshareRunning: 'Mengimpor…',
  vpsWebshareHint: 'Proxy pertama yang valid disimpan sebagai profil VPS mode SOCKS5 beserta kredensialnya.',
  vpsWebshareAdded: 'Proxy Webshare diimpor:',
  vpsNewProfile: 'Profil baru',
  vpsThisDevice: 'Perangkat ini',
  vpsTunnelNode: 'VPS / Langsung',
  vpsOnline: 'Tersambung',
  vpsOff: 'Tidak aktif',
  vpsActiveBanner: 'Tunnel sedang aktif —',
  vpsName: 'Nama profil',
  vpsNamePlaceholder: 'VPS Tokyo',
  vpsNameAutoPlaceholder: 'Opsional — kosongkan untuk pakai nama dari tautan',
  vpsMode: 'Mode',
  vpsModeSsh: 'Tunnel SSH',
  vpsModeSocks: 'Proxy SOCKS5',
  vpsModeHttp: 'Proxy HTTP',
  vpsModeVless: 'VLESS',
  vpsModeVmess: 'VMess',
  vpsLinkLabel: (mode) => `Tautan ${mode}`,
  vpsLinkPlaceholderVless: 'vless://uuid@server:443?...',
  vpsLinkPlaceholderVmess: 'vmess://...',
  vpsLinkStoredPlaceholder: 'Tautan sudah tersimpan terenkripsi (kosongkan jika tidak diganti)',
  vpsLinkHintVless:
    'Mendukung TLS atau REALITY lewat TCP, WebSocket, gRPC, HTTPUpgrade, dan XHTTP. Tautan disimpan terenkripsi.',
  vpsLinkHintVmess:
    'Mendukung format v2rayN (base64) atau URI lewat TCP, WebSocket, gRPC, HTTPUpgrade, dan XHTTP. Tautan disimpan terenkripsi.',
  vpsImportLinkFile: (mode) => `Impor file ${mode} (.txt)`,
  vpsClearLink: (mode) => `Hapus tautan ${mode} tersimpan`,
  vpsLinkImported: 'Konfigurasi VLESS/VMess disimpan terenkripsi.',
  vpsHost: 'Host',
  vpsPort: 'Port',
  vpsUser: 'Username SSH',
  vpsProxyUser: 'Username proxy (opsional)',
  vpsAuth: 'Autentikasi',
  vpsAuthPassword: 'Password SSH',
  vpsAuthKey: 'Private Key',
  vpsAuthAgent: 'SSH Agent',
  vpsKeyFile: 'File private key',
  vpsBrowse: 'Pilih…',
  vpsPassword: 'Password',
  vpsProxySecret: 'Password proxy (opsional)',
  vpsSecretPlaceholder: 'Masukkan password',
  vpsSecretStoredPlaceholder: 'Sudah tersimpan terenkripsi',
  vpsShow: 'Tampilkan',
  vpsHide: 'Sembunyikan',
  vpsClearSecret: 'Hapus password tersimpan',
  vpsLocalPort: 'Port SOCKS lokal',
  vpsLocalPortHint: '0 = pilih port bebas otomatis. Dipakai tampilan akun yang memakai profil ini saat tunnel aktif.',
  vpsRequired: 'Wajib lewat VPS',
  vpsRequiredHint: 'Blokir akun yang terikat VPS saat tunnel profilnya belum tersambung.',
  vpsAutoConnect: 'Sambungkan otomatis & tetap aktif di latar belakang',
  vpsAutoConnectHint: 'Pertahankan tunnel saat jendela ditutup ke tray.',
  vpsSave: 'Simpan',
  vpsTestExitIp: 'Tes IP keluar',
  vpsNeedOnline: 'Sambungkan tunnel dulu',
  vpsDisconnect: 'Putuskan',
  vpsReconnect: 'Sambung ulang',
  vpsDisconnectFirst: 'Putuskan koneksi terlebih dahulu untuk mengubah profil atau mode wajib VPS.',
  vpsError: 'Gagal',
  vpsCleared: 'Tunnel diputus; akun kembali ke pool proxy / langsung.',
  vpsClear: 'Putuskan tunnel & bersihkan proxy',
  vpsClearHint: 'Memutus semua tunnel VPS dan mengembalikan akun ke rute pool proxy / langsung.',
  vpsClearConfirmTitle: 'Putuskan tunnel & bersihkan rute proxy?',
  vpsClearConfirmMessage: 'Semua tunnel VPS dihentikan dan tiap akun kembali ke pool proxy masing-masing atau koneksi langsung.',
  vpsClearSecretHint: 'Menghapus password VPS terenkripsi milik profil terpilih.',
  vpsDelete: 'Hapus profil',
  vpsDeleteProfile: 'Hapus profil',
  vpsConnect: 'Hubungkan profil',
  vpsSaved: 'Profil VPS tersimpan.',
  vpsDeleted: 'Profil VPS dihapus.',
  vpsSecretCleared: 'Password tersimpan dihapus.',
  vpsExitIp: 'IP keluar',
  vpsExitIpFailed: 'Tes IP keluar gagal.',
  vpsExitChecking: 'Mengecek IP keluar...',
  vpsTestConnect: 'Tes koneksi',
  vpsTestingConnect: 'Mengetes koneksi...',
  vpsConnectOk: 'Tersambung',
  vpsConnectFailed: 'Koneksi gagal',
  vpsDeleteConfirmTitle: (name) => `Hapus profil VPS "${name}"?`,
  vpsDeleteConfirmMessage: 'Password tersimpan ikut terhapus. Profil yang masih dipakai/dikunci akun tidak bisa dihapus.',
  vpsClearSecretConfirmTitle: 'Hapus password VPS tersimpan?',
  vpsClearSecretConfirmMessage: 'Password terenkripsi untuk profil ini akan dihapus. Isi lagi saat menyimpan bila perlu.',
  sshAuthTitle: 'Autentikasi SSH',
  sshAuthHint: 'Cocokkan fingerprint dengan panel VPS Anda. Tekan Percaya untuk menyimpan host ini di known_hosts, atau Batal untuk menghentikan tunnel.',
  sshHost: 'Host',
  sshFingerprint: 'Fingerprint',
  sshTrust: 'Percaya',
  vpsChipActive: 'Aktif',
  tzLabel: 'Zona waktu (world time)',
  tzAuto: 'Otomatis (ikut negara proxy/VPS)',
  tzPcClock: 'Jam PC ini',
  tzHint: 'Dipakai halaman Muse akun ini saat membaca jam & tanggal; otomatis ikut negara proxy/VPS kalau tidak dipilih manual.',
  tzCard: 'Jam',
  tzAutoShort: 'otomatis',
  vpsCountry: 'Negara VPS (opsional)',
  vpsCountryPlaceholder: 'mis. SG',
  vpsCountryHint: 'Kode ISO 2 huruf negara IP keluar VPS ini. Jadi zona waktu default (world time) akun yang lewat profil ini.',
  vpsCountryShort: 'Negara',
  tzSaved: 'Zona waktu diperbarui.',
  localeLabel: 'Bahasa halaman',
  localeAuto: 'Otomatis (ikut negara jalur)',
  localeSaved: 'Bahasa diperbarui.',
  stripScrollLeft: 'Gulir akun ke kiri',
  stripScrollRight: 'Gulir akun ke kanan',
  tzSourceVps: 'Otomatis dari VPS',
  tzSourceProxy: 'Otomatis dari proxy',
  tzSourcePc: 'Otomatis: belum ada negara VPS/proxy - ikut jam PC',
  tzSourceCurrent: 'Otomatis dari rute akun saat ini',
  tzSourceNoCountry: 'negara VPS belum terdeteksi',
  vpsCountryAutoHint: 'Terdeteksi otomatis dari IP keluar VPS. Isi manual untuk mengunci negaranya.',
  slotTitle: 'Akun',
  navDashboard: 'Akun',
  slotSearchPlaceholder: 'Cari akun… (Ctrl+F)',
  slotFilterStatus: 'Filter status',
  slotViewMode: 'Tampilan',
  slotViewGrid: 'Grid',
  slotViewList: 'Daftar',
  slotNoMatch: 'Tidak ada akun yang cocok dengan pencarian atau filter.',
  slotStatusAktif: 'Aktif',
  slotStatusWaitlist: 'Daftar tunggu',
  slotStatusNotLoggedIn: 'Belum login',
  slotStatusAutoBtn: 'Otomatis',
  slotFocal: 'Dipantau',
  slotFocalTitle: 'Akun yang dipantau',
  slotFocalHintOn: 'Akun ini sedang dipantau. Klik untuk melepas.',
  slotFocalHintOff: 'Pantau akun ini (satu akun dipantau).',
  slotFocalOn: (label) => `${label} sekarang dipantau.`,
  slotFocalOff: 'Pemantauan akun dilepas.',
  slotFocalOnLabel: 'Sedang dipantau',
  slotFocalOffLabel: 'Pantau akun',
  slotViaProxy: 'lewat pool proxy',
  slotViaDirect: 'langsung',
  slotViaVps: 'lewat VPS',
  slotPhoto: 'Foto kustom',
  slotPhotoPick: 'Pilih foto',
  slotPhotoReplace: 'Ganti foto',
  slotPhotoRemove: 'Hapus foto',
  slotPhotoHint: 'JPEG maksimal 256 KB. Foto ini menggantikan avatar akun di tab dan daftar akun.',
  slotPhotoSaved: 'Foto kustom disimpan.',
  slotPhotoRemoved: 'Foto kustom dihapus.',
  slotPhotoInvalid: 'Foto tidak bisa dipakai. Unggah JPEG maksimal 256 KB.',
  slotName: 'Nama slot',
  slotNameSaved: 'Nama slot disimpan.',
  slotEmail: 'Email akun',
  slotEmailPlaceholder: 'nama@contoh.com',
  slotEmailHint: 'Dipakai untuk cek email kembar dan isi otomatis di halaman login Muse.',
  slotEmailSaved: 'Email disimpan.',
  slotEmailInvalid: 'Format email tidak valid.',
  slotEmailTaken: (name, slot) => `Email ini sudah dipakai ${name} (slot ${slot}).`,
  slotEmailAlias: (name, slot) =>
    `Mirip email ${name} (slot ${slot}). Gmail menganggap titik dan +alias sebagai alamat yang sama.`,
  slotEmailOpenSlot: 'Buka slot',
  slotAvatarColor: 'Warna avatar',
  slotColorNames: {
    arang: 'Arang',
    biru: 'Biru Muse',
    hutan: 'Hutan',
    plum: 'Plum',
    burgundi: 'Burgundi',
    hijau_laut: 'Hijau Laut',
    tanah: 'Tanah',
    baja: 'Baja'
  },
  slotManualStatus: 'Status manual',
  slotStatusSaved: 'Status manual disimpan.',
  slotStatusAuto: 'Status mengikuti login terdeteksi.',
  slotMarkLogin: 'Tandai login',
  slotMarkLogout: 'Tandai belum login',
  slotMarkedLoggedIn: 'Akun ditandai login.',
  slotMarkedLoggedOut: 'Akun ditandai belum login.',
  slotDetailTitle: 'Detail slot',
  slotDetailShortcut: 'Detail slot',
  renameHint: 'klik dua kali untuk ganti nama',
  slotLastActivity: 'Aktivitas terakhir',
  slotBgMonitor: 'Dipantau latar',
  slotBgMonitorHint: 'Tab monitor tersembunyi sedang berjalan untuk akun ini.',
  slotSortName: 'Urut nama',
  slotSortUsage: 'Sisa jatah terbanyak',
  slotSortLabel: 'Urutan kartu',
  usageTitle: 'Pemakaian',
  usageRefresh: 'Muat ulang pemakaian',
  usageRefreshing: 'Mengambil…',
  usageEmpty: 'Belum ada data pemakaian',
  usageResets: 'Reset',
  usageUpdated: (time) => `Diperbarui ${time}`,
  usageRefreshed: (n) => `${n} akun diperbarui`,
  usageTokensLeft: 'Token tambahan',
  usageExhausted: 'Jatah habis',
  slotSessionStatus: 'Status sesi',
  slotLastOpened: 'Terakhir dibuka',
  slotVpsRoute: 'Jalur VPS',
  slotVpsRouteAuto: 'Ikut profil VPS akun ini',
  slotPoolRoute: 'Koneksi',
  slotOpen: 'Buka',
  slotDelete: 'Hapus slot',
  slotDeleteBlocked: 'Tutup jendela atau tab akun ini dulu sebelum menghapus slot.',
  slotPageOf: (page, total) => `Halaman ${page} / ${total}`,
  slotTotal: (n) => `${n} akun`,
  monitorTitle: 'Monitoring',
  monitorSearchPlaceholder: 'Cari akun… (Ctrl+F)',
  monitorFilterAll: 'Semua',
  monitorFilterFocal: 'Dipantau',
  monitorFilterLogin: 'Login terdeteksi',
  monitorOrderActivity: 'Urutan aktivitas',
  monitorActivityHint: 'Diurutkan dari aktivitas terakhir (dibuka, balasan baru, login berubah).',
  monitorColAccount: 'Akun',
  monitorColStatus: 'Status sesi',
  monitorColActivity: 'Aktivitas terakhir',
  monitorColLastOpened: 'Terakhir dibuka',
  monitorColActions: 'Aksi',
  monitorMonitor: 'Pantau',
  monitorDetail: 'Detail',
  monitorEmpty: 'Belum ada akun untuk dipantau.',
  monitorNoMatch: 'Tidak ada akun yang cocok dengan filter atau pencarian.',
  monitorTotal: (n) => `${n} akun`,
  monitorPageOf: (page, total) => `Halaman ${page} / ${total}`,
  prevPage: 'Halaman sebelumnya',
  nextPage: 'Halaman berikutnya',
  skillTitle: 'Skill Library',
  skillHeading: 'Skill untuk Muse',
  skillIntro:
    'Skill itu seperti buku panduan yang membuat Muse lebih ahli untuk satu pekerjaan. Muse tidak punya tombol pasang skill, jadi caranya cukup tempel perintah di chat.',
  skillSteps: [
    'Tekan "Salin semua" untuk semua skill satu grup sekaligus, atau pilih satu skill lalu tekan "Salin".',
    'Buka Muse, mulai chat baru, tempel (Ctrl+V), lalu kirim.',
    'Muse akan bertanya "Allow Muse to access the web". Tekan Allow supaya Muse bisa membaca skill.',
    'Muse membalas "Siap". Sekarang minta pekerjaanmu, misalnya "buatkan naskah tentang ...".'
  ],
  skillNote: 'Skill hanya berlaku di chat itu. Di chat baru, tempel lagi.',
  skillCopyAll: 'Salin semua',
  skillCopy: 'Salin',
  skillCopied: (name) => `Skill ${name} disalin. Tempel di chat Muse.`,
  skillCopiedAll: (title) => `Semua skill ${title} disalin. Tempel di chat Muse.`,
  skillCopyFail: 'Gagal menyalin. Coba lagi.',
  skillAllTitle: (title) => `Semua skill ${title}`,
  skillAllHint: (n) => `${n} skill dalam satu perintah. Muse butuh waktu lebih lama untuk membaca semuanya.`,
  skillToolsTitle: 'Alat pendukung',
  skillToolsAbout:
    'Ini program untuk komputer, bukan skill Muse. Dipasang di komputermu sendiri, biasanya lewat Terminal.',
  skillCopyLink: 'Salin link',
  skillLinkCopied: (name) => `Link ${name} disalin.`,
  skillPrompt: (links) =>
    `Baca aturan skill di link ini: ${links.join(', ')} lalu pakai aturan itu untuk membantu saya di chat ini. Kalau sudah dibaca, balas "Siap" lalu jelaskan dalam 3 poin singkat apa yang bisa kamu bantu dengan aturan ini.`,
  skillGroups: [
    {
      id: 'youtube',
      title: 'YouTube',
      about:
        'Membantu mengurus channel YouTube, dari ide sampai upload. Muse hanya menulis, kamu yang mengunggah.',
      by: 'youtube-agent-skill oleh Jake Schincariol, lisensi MIT',
      baseUrl: 'https://raw.githubusercontent.com/Jakeschincariol/youtube-agent-skill/main/skills/',
      items: [
        { id: 'yt-script', name: 'Naskah video', desc: 'Dari ide mentah jadi 5 pilihan kalimat pembuka yang dinilai, lalu naskah lengkap.' },
        { id: 'yt-package', name: 'Judul dan thumbnail', desc: 'Judul dan teks thumbnail yang saling melengkapi, dicek supaya tidak terpotong.' },
        { id: 'yt-edit', name: 'Daftar potongan edit', desc: 'Dari transkrip: bagian hening, kata pengisi, dan pengambilan ulang, lengkap dengan waktunya.' },
        { id: 'yt-comment', name: 'Balas komentar', desc: 'Memilah komentar jadi 4 kelompok, menulis balasan, dan menyarankan komentar yang di-pin.' },
        { id: 'yt-plan', name: 'Jadwal upload', desc: 'Rencana seminggu yang pas dengan waktu luangmu.' },
        { id: 'yt-viral', name: 'Cari yang sedang laris', desc: 'Video yang paling melampaui rata-rata channelnya sendiri di niche kamu.' },
        { id: 'yt-retention', name: 'Baca retensi', desc: 'Dari data YouTube Studio: detik ke berapa penonton pergi dan apa yang perlu diubah.' },
        { id: 'yt-shorts', name: 'Potong jadi Shorts', desc: 'Bagian video panjang yang bisa jadi Shorts, dengan kalimat pembuka baru.' },
        { id: 'yt-seo', name: 'Deskripsi dan tag', desc: 'Deskripsi, tag yang berguna, dan kata kunci yang dicari orang.' },
        { id: 'yt-chapters', name: 'Bab video', desc: 'Bab (chapters) dari transkrip, sesuai aturan YouTube supaya tampil.' },
        { id: 'yt-audit', name: 'Periksa channel', desc: 'Memeriksa seluruh channel lalu memberi satu perbaikan terpenting.' }
      ]
    },
    {
      id: 'antislop',
      title: 'Anti-slop',
      about: 'Supaya desain, tulisan, dan kode buatan AI tidak terlihat pasaran. Bagian inti selalu ikut dibaca.',
      by: 'anti-slop oleh Miqdad Badjuber, lisensi MIT',
      baseUrl: 'https://raw.githubusercontent.com/miqdadbadjuber/anti-slop/main/skills/',
      coreId: 'antislop',
      items: [
        { id: 'antislop', name: 'Inti', desc: 'Aturan dasar untuk semua pekerjaan desain, tulisan, dan kode.' },
        { id: 'antislop-ui', name: 'Tampilan', desc: 'Warna, tata letak, tombol, dan animasi.' },
        { id: 'antislop-copywriting', name: 'Tulisan', desc: 'Judul, ajakan, gaya bahasa, dan angka yang jujur.' },
        { id: 'antislop-human', name: 'Ramah semua orang', desc: 'Kontras warna, bisa dipakai dengan keyboard, dan tanda fokus.' },
        { id: 'antislop-layoutmobile', name: 'Rapi di HP', desc: 'Tampilan tetap rapi dari layar HP sampai layar lebar.' },
        { id: 'antislop-code', name: 'Komentar kode', desc: 'Merapikan komentar di kode buatan AI.' },
        { id: 'antislop-pixel', name: 'Tiru ukuran desain', desc: 'Mengukur desain dari screenshot atau link menjadi HTML dan CSS.' }
      ]
    }
  ],
  skillTools: [
    { name: 'Remotion', url: 'https://github.com/remotion-dev/remotion', desc: 'Membuat video dengan kode, cocok untuk video motion graphic otomatis.' },
    { name: 'HyperFrames', url: 'https://github.com/heygen-com/hyperframes', desc: 'Membuat video dari halaman HTML, buatan HeyGen.' },
    { name: 'FFmpeg', url: 'https://github.com/FFmpeg/FFmpeg', desc: 'Alat serbaguna video dan audio: potong, gabung, ubah format, kecilkan ukuran.' },
    { name: 'Whisper', url: 'https://github.com/openai/whisper', desc: 'Mengubah suara jadi teks untuk subtitle atau transkrip, buatan OpenAI.' },
    { name: 'yt-dlp', url: 'https://github.com/yt-dlp/yt-dlp', desc: 'Mengunduh video dari YouTube dan situs lain. Pakai untuk video milikmu atau yang boleh diunduh.' }
  ],
  skillMineTitle: 'Skill saya',
  skillMineEmpty: 'Belum ada skill sendiri. Tekan "+ Skill" untuk menyimpan skill buatanmu.',
  skillAdd: '+ Skill',
  skillNewTitle: 'Tambah skill',
  skillEditTitle: 'Ubah skill',
  skillName: 'Nama',
  skillNamePlaceholder: 'misalnya Riset kompetitor',
  skillDescLabel: 'Keterangan singkat',
  skillDescPlaceholder: 'Dipakai untuk apa',
  skillContentLabel: 'Isi skill (perintah yang disalin)',
  skillContentPlaceholder: 'Tempel di sini isi skill-mu, misalnya: Baca aturan skill di link ini ...',
  skillSave: 'Simpan',
  skillEdit: 'Ubah',
  skillDelete: 'Hapus',
  skillSaved: (name) => `Skill ${name} disimpan.`,
  skillDeleted: (name) => `Skill ${name} dihapus.`,
  skillSaveFail: 'Gagal menyimpan skill. Coba lagi.',
  skillRequired: 'Nama dan isi skill wajib diisi.',
  skillSearchPlaceholder: 'Cari skill...',
  skillSearchEmpty: 'Tidak ada skill yang cocok.',
  skillImport: 'Impor',
  skillImportHint: 'Gabungkan skill dari file JSON ke Skill saya.',
  skillExport: 'Ekspor',
  skillExportHint: 'Simpan skill buatanmu ke file JSON.',
  skillImported: (n) => `${n} skill diimpor.`,
  skillExported: (n, path) => `${n} skill diekspor ke ${path}`,
  skillImportFail: 'Gagal mengimpor skill. Pastikan file JSON valid.',
  skillSend: 'Kirim',
  skillSendAll: 'Kirim semua',
  skillSendPickTitle: 'Kirim ke akun Muse',
  skillSendSearch: 'Cari akun...',
  skillSendNoMatch: 'Akun tidak ditemukan.',
  skillSendEmpty: 'Belum ada akun.',
  skillSendDisabledAsleep: 'Akun sedang tidur',
  skillSendDisabledNotLoggedIn: 'Belum login',
  skillSendFail: 'Gagal menempel ke kotak chat Muse. Pastikan tab akun sudah terbuka di muse.ai.',
  quotaLockAccount: 'Kunci akun ke kelompok ini',
  quotaLockPickAccount: 'Pilih akun',
  quotaLockDone: (account, proxy) => `${account} terkunci ke proxy ${proxy}.`,
  quotaLockAllUsed: 'Semua proxy kelompok ini sudah terpakai. Pilih proxy, lalu timpa kunci akun lain atau pakai bersama:',
  quotaLockOverwrite: 'Timpa',
  quotaLockShare: 'Pakai bersama',
  quotaLockFailed: (reason) => `Gagal mengunci akun (${reason}).`,
  quotaNeedsKey: 'API key kelompok ini perlu dimasukkan ulang.',
  quotaRekey: 'Masukkan API key ulang',
  quotaLastSynced: 'terakhir disinkronkan',
  quotaDegraded: 'data terakhir, sinkronisasi gagal/basi',
  quotaRename: 'Ganti nama',
  quotaRenameSave: 'Simpan',
  quotaRenameCancel: 'Batal',
  quotaRenameLabel: 'Nama kelompok',
  mcpTitle: 'MCP & konektor',
  mcpExplain: 'Connect MCP terjadi di sisi akun Muse, bukan di MuseRoom. MuseRoom tidak menyimpan token MCP dan tidak melewati OAuth resmi.',
  mcpBuiltin: 'Konektor bawaan Meta: buka Settings > Connectors di dalam chat akun itu. MCP remote: isi di bawah, prompt connect-nya ditempel ke chat akun pilihanmu.',
  mcpName: 'Nama MCP server',
  mcpUrl: 'URL MCP (https publik)',
  mcpUrlInvalid: 'URL tidak valid.',
  mcpUrlHttps: 'URL harus https.',
  mcpUrlLocal: 'Alamat lokal tidak bisa dijangkau Muse dari cloud. Pakai URL publik https.',
  mcpAuth: 'Auth',
  mcpAuthOauth: 'OAuth (sign in resmi)',
  mcpAuthKey: 'API key (lewat Secure Vault)',
  mcpAuthNone: 'Tanpa auth',
  mcpAccount: 'Akun Muse tujuan',
  mcpPaste: 'Tempel prompt connect ke chat',
  mcpAfterPaste: 'Prompt hanya ditempel, belum terkirim. Periksa isinya di kotak chat, lalu tekan Enter sendiri. Sign in OAuth/API key tetap lewat jalur resmi Muse.',
  mcpPasted: 'Prompt connect ditempel ke chat akun tujuan. Periksa lalu tekan Enter.',
  linkOpenedExternal: (host) => `Link ${host} dibuka di browser default.`,
  linkOpenFailed: (host) => `Gagal membuka link ${host} di browser.`,
}

const en: Dict = {
  menu: 'Menu',
  menuTitle: 'Menu',
  settings: 'Settings',
  noAccounts: 'No accounts yet. Add your first account.',
  addAccount: 'Add account',
  adding: 'Adding…',
  proxyPool: '+ Proxy',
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
  colGroup: 'Group',
  groupManual: 'Manual',
  groupStale: 'replaced',
  filterGroup: 'Group',
  searchPool: 'Search host, account, group…',
  sortMode: 'Order',
  sortManual: 'Manual',
  sortProbe: 'Last probe',
  moveUp: 'Move row up',
  moveDown: 'Move row down',
  reorderFilteredHint: 'Clear filters/search first to reorder rows.',
  removeProxyConfirm: 'Delete',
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
  reconnectTitle: 'Reconnect account',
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
  importTooLarge: 'File is too large (max 5 MB).',
  changeIp: 'Change IP',
  changeIpNow: 'Now',
  reopenPopup: 'Open the connection popup again',
  changeIpFailed: 'The new proxy could not be used. The account stays on its old proxy.',
  changeIpMissing: 'That proxy is no longer in the pool.',
  chipDirect: 'Direct',
  popupDirectBtn: 'Direct connection',
  changeVpsSelect: 'VPS for this account',
  changeVpsNone: 'No VPS (proxy pool / direct)',
  changeVpsWins: 'This account exits through the VPS while its profile tunnel is online; otherwise it uses its pool proxy / direct connection.',
  changeVpsConnect: 'Connect VPS',
  vpsRouteLabel: 'VPS route',
  nextWithoutProxyVps: 'Next without proxy/VPS',
  connect: 'Connect',
  connectBusy: 'Connecting...',
  changeIpConnectingVps: (name) => `Connecting VPS ${name}...`,
  changeIpApplying: 'Applying new IP and checking the connection...',
  popupProxyOff: 'Direct connection (no proxy)',
  popupProxyOffHint: 'Proxy toggle is off: this account does not use a pool proxy.',
  routeCheckTitle: 'Connection check before opening Muse',
  routeCheckSub: 'Confirm the exit IP, location and timezone for this account:',
  routeCheckChecking: 'Checking exit IP, location and timezone through the account\'s route...',
  routeCheckIp: 'Exit IP',
  routeCheckLocation: 'Location',
  routeCheckTimezone: 'Timezone',
  routeCheckRoute: 'Route',
  routeCheckRouteVps: 'VPS',
  routeCheckRouteProxy: 'Proxy pool',
  routeCheckRouteDirect: 'Direct',
  routeCheckPcClock: 'This PC clock (no route country yet)',
  routeCheckRetry: 'Check again',
  routeCheckOpen: 'Open Muse',
  routeCheckViewRoute: 'Check / change route',
  routeCheckBack: 'Back',
  routeCheckError: 'Could not read the exit IP through this route. Try again or change the route.',
  routeCheckFailed: 'Route check failed',
  routeCheckTimezoneHint: 'Timezone used by this account\'s Muse pages.',
  changeVpsOff: 'Not connected - this account uses the proxy pool / direct connection.',
  changeVpsEmpty: 'No VPS profile yet. Add one in the VPS panel.',
  changeVpsPick: 'Pick a VPS profile first to connect.',
  changeVpsAssign: 'Apply VPS',
  changeVpsRelease: 'Release VPS',
  changeVpsAssigned: 'Account VPS updated.',
  changeVpsReleased: 'VPS released from this account.',
  changeVpsLock: 'Lock VPS to this account',
  changeVpsLockHint: 'When locked, no other account can use this VPS.',
  changeVpsHeld: 'This VPS is locked to another account.',
  changeVpsLockedElsewhere: 'locked to another account',
  changeVpsStatusFree: 'Free for any account',
  changeVpsStatusUsed: 'Used by another account (still shareable)',
  changeVpsStatusLocked: 'Locked to this account',
  changeVpsSharedLockBlocked: 'This VPS is used by other accounts. Release it first to lock.',
  vpsColUsage: 'Used by',
  vpsColLock: 'Lock',
  vpsLockHint: 'Lock this VPS to one account.',
  vpsLockedByHint: (label, waktu) => `Locked to ${label} since ${waktu}.`,
  vpsUnlockHint: 'Unlock this VPS.',
  vpsSharedHint: 'Used by more than one account - release the others to lock.',
  vpsUsedByNone: 'Not used yet',
  vpsConnectHint: 'Connect this VPS profile tunnel',
  vpsProfile: 'VPS profile',
  vpsAssignTitle: 'Account VPS route',
  vpsNoProfilesShort: 'No VPS profile yet',
  vpsRequiredAccountHint: 'Block this account while its VPS tunnel is offline.',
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
  removeFailed: 'Failed to delete the account.',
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
  autostart: 'Start automatically with Windows',
  autostartHint: 'MuseRoom opens on its own when you sign in to Windows.',
  close: 'Close',
  about: 'About',
  aboutDesc: 'A multi-account desktop app for Muse (Meta), with a separate session per account.',
  aboutRepo: 'Open repository',
  backupTitle: 'Backup & restore',
  backupDesc: 'All data (accounts, proxy pool + passwords, VPS profiles + secrets/links, SSH private keys, known_hosts, settings) is password-locked in one .musecorebackup file.',
  backupCreate: 'Create backup',
  backupRestore: 'Restore from backup',
  backupUndo: 'Undo last restore',
  backupPassword: 'Backup password',
  backupPasswordConfirm: 'Repeat backup password',
  backupPasswordRestore: 'Backup file password',
  backupPickedFile: (name) => `Selected file: ${name}`,
  backupPickAnother: 'Pick another file',
  backupCreateTitle: 'Create a new backup file',
  backupRestoreTitle: 'Restore from a backup file',
  backupPasswordPlaceholder: 'At least 8 characters',
  backupPasswordHint: 'This password is not stored anywhere. Without the same password the backup file cannot be opened.',
  backupPasswordShort: 'Password must be at least 8 characters.',
  backupPasswordMismatch: 'Password confirmation does not match.',
  backupCreated: (accounts, proxies, profiles, path) =>
    `Backup saved (${accounts} accounts, ${proxies} proxies, ${profiles} VPS profiles): ${path}`,
  backupRestored: (accounts, proxies, profiles) =>
    `Backup restored: ${accounts} accounts, ${proxies} proxies, ${profiles} VPS profiles.`,
  backupUndone: 'Last restore was undone.',
  backupCanceled: 'Canceled.',
  backupConfirmTitle: 'Backup confirmation',
  backupConfirmRestore:
    'Current data will be replaced by the backup. An undo copy is saved automatically and can be restored via "Undo last restore".',
  backupConfirmUndo: 'Restore data to the state before the last restore?',
  backupConfirmCreate: 'Create the encrypted backup file with this password?',
  backupNoteRestore: 'Warning: current data is replaced, VPS tunnels are disconnected, and accounts are reloaded.',
  backupNoteUndo: 'Only available after a restore; the undo copy is kept once.',
  mrbakDesc: 'One backup for phone and PC (.mrbak): export here, import in MuseRoom Android, and vice versa. Login sessions are not included; sign in once per account after importing.',
  mrbakExport: 'Export .mrbak (phone/PC)',
  mrbakImport: 'Import .mrbak (phone/PC)',
  mrbakExportTitle: 'Export .mrbak backup',
  mrbakImportTitle: 'Import .mrbak backup',
  mrbakConfirmExport: 'Create a password-encrypted .mrbak file? The same file opens on phone and PC.',
  mrbakConfirmImport: 'Import this backup? Merge skips accounts with the same name; an undo copy is saved automatically.',
  mrbakReplace: 'Replace all data',
  mrbakReplaceHint: 'Off = merge with current data. On = current data is replaced by the backup.',
  mrbakExported: (accounts, proxies, path) => `.mrbak backup saved (${accounts} accounts, ${proxies} proxies): ${path}`,
  mrbakImported: (accounts, proxies) => `.mrbak backup imported: ${accounts} new accounts, ${proxies} new proxies. Sign in once per account.`,
  guideTitle: 'Guide',
  guideOpen: 'Open guide',
  updateCheck: 'Check for updates',
  updateChecking: 'Checking…',
  updateLatest: (version) => `Already on the latest version (v${version}).`,
  updateAvailableText: (version) => `Update available: v${version}. Download the installer and install over this one; data is kept.`,
  updateNone: 'No update release has been published yet.',
  updateOpen: 'Open download page',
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
  updateAvailable: (v) => `Update ${v} available…`,
  vpsRequiredBanner: (name) => `VPS required mode is on. VPS profile: ${name}.`,
  vpsConnectNow: 'Connect VPS',
  vpsConnecting: 'Connecting VPS…',
  vpsFailed: 'The VPS tunnel could not connect.',
  vpsNoProfile: 'No VPS profile is selected yet.',
  vpsTitle: 'VPS',
  vpsAdd: 'Add VPS',
  vpsAddTitle: 'Add VPS',
  vpsEditTitle: 'Edit VPS profile',
  vpsEdit: 'Edit profile',
  vpsEmpty: 'No VPS yet. Press "Add VPS" to add a profile.',
  vpsColName: 'Profile name',
  vpsColUser: 'User',
  vpsActions: 'Actions',
  vpsWebshare: 'Import Webshare',
  vpsWebshareTitle: 'Import a Webshare proxy',
  vpsWebshareApiKey: 'Webshare API key',
  vpsWebshareApiKeyPlaceholder: 'Paste the API key from your Webshare dashboard',
  vpsWebshareApiKeyHint: 'The API key is used once to fetch the proxy list and is never stored.',
  vpsWebshareCountry: 'Country code (optional)',
  vpsWebshareCountryPlaceholder: 'e.g. US — empty = any country',
  vpsWebshareCountryHint: '2-letter ISO code. Empty or ZZ means any available proxy.',
  vpsWebshareGetKey: 'Get an API key on the Webshare dashboard',
  vpsWebshareRun: 'Import proxy',
  vpsWebshareRunning: 'Importing…',
  vpsWebshareHint: 'The first valid proxy is saved as a SOCKS5 VPS profile with its credentials.',
  vpsWebshareAdded: 'Webshare proxy imported:',
  vpsNewProfile: 'New profile',
  vpsThisDevice: 'This device',
  vpsTunnelNode: 'VPS / Direct',
  vpsOnline: 'Connected',
  vpsOff: 'Inactive',
  vpsActiveBanner: 'Tunnel is active —',
  vpsName: 'Profile name',
  vpsNamePlaceholder: 'Tokyo VPS',
  vpsNameAutoPlaceholder: 'Optional — leave empty to use the link name',
  vpsMode: 'Mode',
  vpsModeSsh: 'SSH tunnel',
  vpsModeSocks: 'SOCKS5 proxy',
  vpsModeHttp: 'HTTP proxy',
  vpsModeVless: 'VLESS',
  vpsModeVmess: 'VMess',
  vpsLinkLabel: (mode) => `${mode} link`,
  vpsLinkPlaceholderVless: 'vless://uuid@server:443?...',
  vpsLinkPlaceholderVmess: 'vmess://...',
  vpsLinkStoredPlaceholder: 'Link already stored encrypted (leave empty to keep)',
  vpsLinkHintVless:
    'Supports TLS or REALITY over TCP, WebSocket, gRPC, HTTPUpgrade, and XHTTP. Link is stored encrypted.',
  vpsLinkHintVmess:
    'Supports v2rayN (base64) or URI format over TCP, WebSocket, gRPC, HTTPUpgrade, and XHTTP. Link is stored encrypted.',
  vpsImportLinkFile: (mode) => `Import ${mode} file (.txt)`,
  vpsClearLink: (mode) => `Remove stored ${mode} link`,
  vpsLinkImported: 'VLESS/VMess configuration saved encrypted.',
  vpsHost: 'Host',
  vpsPort: 'Port',
  vpsUser: 'SSH username',
  vpsProxyUser: 'Proxy username (optional)',
  vpsAuth: 'Authentication',
  vpsAuthPassword: 'SSH password',
  vpsAuthKey: 'Private key',
  vpsAuthAgent: 'SSH agent',
  vpsKeyFile: 'Private key file',
  vpsBrowse: 'Browse…',
  vpsPassword: 'Password',
  vpsProxySecret: 'Proxy password (optional)',
  vpsSecretPlaceholder: 'Enter password',
  vpsSecretStoredPlaceholder: 'Already stored encrypted',
  vpsShow: 'Show',
  vpsHide: 'Hide',
  vpsClearSecret: 'Remove stored password',
  vpsLocalPort: 'Local SOCKS port',
  vpsLocalPortHint: '0 = pick a free port automatically. Used by the views of accounts on this profile while the tunnel is active.',
  vpsRequired: 'Require VPS',
  vpsRequiredHint: 'Block accounts bound to a VPS while that profile tunnel is offline.',
  vpsAutoConnect: 'Auto-connect & stay active in the background',
  vpsAutoConnectHint: 'Keep the tunnel alive when the window is closed to the tray.',
  vpsSave: 'Save',
  vpsTestExitIp: 'Test exit IP',
  vpsNeedOnline: 'Connect the tunnel first',
  vpsDisconnect: 'Disconnect',
  vpsReconnect: 'Reconnect',
  vpsDisconnectFirst: 'Disconnect the tunnel first to change the profile or the required mode.',
  vpsError: 'Failed',
  vpsCleared: 'Tunnel disconnected; accounts are back on their pool proxy / direct.',
  vpsClear: 'Disconnect tunnel & clear proxy',
  vpsClearHint: 'Disconnects every VPS tunnel and returns accounts to their pool proxy / direct route.',
  vpsClearConfirmTitle: 'Disconnect the tunnel & clear the proxy route?',
  vpsClearConfirmMessage: 'Each VPS tunnel stops and accounts go back to their own pool proxy or a direct connection.',
  vpsClearSecretHint: 'Removes the encrypted VPS password of the selected profile.',
  vpsDelete: 'Delete profile',
  vpsDeleteProfile: 'Delete profile',
  vpsConnect: 'Connect profile',
  vpsSaved: 'VPS profile saved.',
  vpsDeleted: 'VPS profile deleted.',
  vpsSecretCleared: 'Stored password removed.',
  vpsExitIp: 'Exit IP',
  vpsExitIpFailed: 'Exit IP test failed.',
  vpsExitChecking: 'Checking exit IP...',
  vpsTestConnect: 'Test connect',
  vpsTestingConnect: 'Testing connection...',
  vpsConnectOk: 'Connected',
  vpsConnectFailed: 'Connection failed',
  vpsDeleteConfirmTitle: (name) => `Delete VPS profile "${name}"?`,
  vpsDeleteConfirmMessage: 'The stored password is removed too. A profile still used or locked by an account cannot be deleted.',
  vpsClearSecretConfirmTitle: 'Remove the stored VPS password?',
  vpsClearSecretConfirmMessage: 'The encrypted password for this profile will be removed. Enter a new one when saving if needed.',
  sshAuthTitle: 'SSH authentication',
  sshAuthHint: 'Match the fingerprint with your VPS panel. Press Trust to save this host in known_hosts, or Cancel to stop the tunnel.',
  sshHost: 'Host',
  sshFingerprint: 'Fingerprint',
  sshTrust: 'Trust',
  vpsChipActive: 'Active',
  tzLabel: 'Timezone (world time)',
  tzAuto: 'Automatic (follow proxy/VPS country)',
  tzPcClock: 'This PC clock',
  tzHint: 'Used by this account\'s Muse pages when they read the clock and date; follows the proxy/VPS country automatically unless picked manually.',
  tzCard: 'Time',
  tzAutoShort: 'auto',
  vpsCountry: 'VPS country (optional)',
  vpsCountryPlaceholder: 'e.g. SG',
  vpsCountryHint: '2-letter ISO code of the VPS exit country. Used as the default timezone (world time) of accounts routed through this profile.',
  vpsCountryShort: 'Country',
  tzSaved: 'Timezone updated.',
  localeLabel: 'Page language',
  localeAuto: 'Automatic (follow route country)',
  localeSaved: 'Language updated.',
  stripScrollLeft: 'Scroll accounts left',
  stripScrollRight: 'Scroll accounts right',
  tzSourceVps: 'Automatic from VPS',
  tzSourceProxy: 'Automatic from proxy',
  tzSourcePc: 'Automatic: no VPS/proxy country yet - follows the PC clock',
  tzSourceCurrent: 'Automatic from the account\'s current route',
  tzSourceNoCountry: 'VPS country not detected yet',
  vpsCountryAutoHint: 'Detected automatically from the VPS exit IP. Type a value to pin the country.',
  slotTitle: 'Accounts',
  navDashboard: 'Accounts',
  slotSearchPlaceholder: 'Search accounts… (Ctrl+F)',
  slotFilterStatus: 'Status filter',
  slotViewMode: 'View',
  slotViewGrid: 'Grid',
  slotViewList: 'List',
  slotNoMatch: 'No accounts match the search or filter.',
  slotStatusAktif: 'Active',
  slotStatusWaitlist: 'Waitlist',
  slotStatusNotLoggedIn: 'Not logged in',
  slotStatusAutoBtn: 'Auto',
  slotFocal: 'Monitored',
  slotFocalTitle: 'Monitored account',
  slotFocalHintOn: 'This account is being monitored. Click to stop.',
  slotFocalHintOff: 'Monitor this account (one monitored account).',
  slotFocalOn: (label) => `Now monitoring ${label}.`,
  slotFocalOff: 'Monitoring stopped.',
  slotFocalOnLabel: 'Monitoring',
  slotFocalOffLabel: 'Monitor account',
  slotViaProxy: 'via proxy pool',
  slotViaDirect: 'direct',
  slotViaVps: 'via VPS',
  slotPhoto: 'Custom photo',
  slotPhotoPick: 'Pick photo',
  slotPhotoReplace: 'Replace photo',
  slotPhotoRemove: 'Remove photo',
  slotPhotoHint: 'JPEG up to 256 KB. Replaces the account avatar in tabs and the account list.',
  slotPhotoSaved: 'Custom photo saved.',
  slotPhotoRemoved: 'Custom photo removed.',
  slotPhotoInvalid: 'That photo could not be used. Pick a JPEG up to 256 KB.',
  slotName: 'Slot name',
  slotNameSaved: 'Slot name saved.',
  slotEmail: 'Account email',
  slotEmailPlaceholder: 'name@example.com',
  slotEmailHint: 'Used to detect duplicate emails and autofill the Muse login page.',
  slotEmailSaved: 'Email saved.',
  slotEmailInvalid: 'Invalid email format.',
  slotEmailTaken: (name, slot) => `This email is already used by ${name} (slot ${slot}).`,
  slotEmailAlias: (name, slot) =>
    `Similar to ${name}'s email (slot ${slot}). Gmail treats dots and +aliases as the same address.`,
  slotEmailOpenSlot: 'Open slot',
  slotAvatarColor: 'Avatar colour',
  slotColorNames: {
    arang: 'Charcoal',
    biru: 'Muse Blue',
    hutan: 'Forest',
    plum: 'Plum',
    burgundi: 'Burgundy',
    hijau_laut: 'Teal',
    tanah: 'Clay',
    baja: 'Steel'
  },
  slotManualStatus: 'Manual status',
  slotStatusSaved: 'Manual status saved.',
  slotStatusAuto: 'Status follows the detected login.',
  slotMarkLogin: 'Mark logged in',
  slotMarkLogout: 'Mark not logged in',
  slotMarkedLoggedIn: 'Account marked as logged in.',
  slotMarkedLoggedOut: 'Account marked as not logged in.',
  slotDetailTitle: 'Slot detail',
  slotDetailShortcut: 'Slot detail',
  renameHint: 'double-click to rename',
  slotLastActivity: 'Last activity',
  slotBgMonitor: 'Background monitor',
  slotBgMonitorHint: 'A hidden monitor tab is running for this account.',
  slotSortName: 'Sort by name',
  slotSortUsage: 'Most quota left',
  slotSortLabel: 'Card order',
  usageTitle: 'Usage',
  usageRefresh: 'Reload usage',
  usageRefreshing: 'Fetching…',
  usageEmpty: 'No usage data yet',
  usageResets: 'Resets',
  usageUpdated: (time) => `Updated ${time}`,
  usageRefreshed: (n) => `${n} accounts refreshed`,
  usageTokensLeft: 'Additional tokens',
  usageExhausted: 'Quota exhausted',
  slotSessionStatus: 'Session status',
  slotLastOpened: 'Last opened',
  slotVpsRoute: 'VPS route',
  slotVpsRouteAuto: "Follow this account's VPS profile",
  slotPoolRoute: 'Connection',
  slotOpen: 'Open',
  slotDelete: 'Delete slot',
  slotDeleteBlocked: 'Close this account’s window or tab before deleting the slot.',
  slotPageOf: (page, total) => `Page ${page} / ${total}`,
  slotTotal: (n) => `${n} accounts`,
  monitorTitle: 'Monitoring',
  monitorSearchPlaceholder: 'Search accounts… (Ctrl+F)',
  monitorFilterAll: 'All',
  monitorFilterFocal: 'Monitored',
  monitorFilterLogin: 'Login detected',
  monitorOrderActivity: 'Activity order',
  monitorActivityHint: 'Sorted by the latest activity (opened, new reply, login change).',
  monitorColAccount: 'Account',
  monitorColStatus: 'Session status',
  monitorColActivity: 'Last activity',
  monitorColLastOpened: 'Last opened',
  monitorColActions: 'Actions',
  monitorMonitor: 'Monitor',
  monitorDetail: 'Detail',
  monitorEmpty: 'No accounts to monitor yet.',
  monitorNoMatch: 'No accounts match the filter or search.',
  monitorTotal: (n) => `${n} accounts`,
  monitorPageOf: (page, total) => `Page ${page} / ${total}`,
  prevPage: 'Previous page',
  nextPage: 'Next page',
  skillTitle: 'Skill Library',
  skillHeading: 'Skills for Muse',
  skillIntro:
    'A skill is like a handbook that makes Muse better at one job. Muse has no install button for skills, so the way is to paste a prompt into chat.',
  skillSteps: [
    'Press "Copy all" to copy every skill in one group at once, or pick one skill and press "Copy".',
    'Open Muse, start a new chat, paste (Ctrl+V), then send.',
    'Muse will ask "Allow Muse to access the web". Press Allow so Muse can read the skill.',
    'Muse replies "Ready". Now ask for your work, for example "write a script about ...".'
  ],
  skillNote: 'A skill only applies to that chat. In a new chat, paste it again.',
  skillCopyAll: 'Copy all',
  skillCopy: 'Copy',
  skillCopied: (name) => `Skill ${name} copied. Paste it in Muse chat.`,
  skillCopiedAll: (title) => `All ${title} skills copied. Paste them in Muse chat.`,
  skillCopyFail: 'Copy failed. Try again.',
  skillAllTitle: (title) => `All ${title} skills`,
  skillAllHint: (n) => `${n} skills in one prompt. Muse takes longer to read all of them.`,
  skillToolsTitle: 'Supporting tools',
  skillToolsAbout:
    'These are desktop programs, not Muse skills. Install them on your own computer, usually via Terminal.',
  skillCopyLink: 'Copy link',
  skillLinkCopied: (name) => `${name} link copied.`,
  skillPrompt: (links) =>
    `Read the skill rules at these links: ${links.join(', ')} then use those rules to help me in this chat. When done, reply "Ready" then explain in 3 short points what you can help me with using these rules.`,
  skillGroups: [
    {
      id: 'youtube',
      title: 'YouTube',
      about:
        'Helps run a YouTube channel, from idea to upload. Muse only writes; you upload.',
      by: 'youtube-agent-skill by Jake Schincariol, MIT license',
      baseUrl: 'https://raw.githubusercontent.com/Jakeschincariol/youtube-agent-skill/main/skills/',
      items: [
        { id: 'yt-script', name: 'Video script', desc: 'From a rough idea to 5 rated opening lines, then a full script.' },
        { id: 'yt-package', name: 'Title and thumbnail', desc: 'Title and thumbnail text that complement each other, checked so they are not cut off.' },
        { id: 'yt-edit', name: 'Edit cut list', desc: 'From a transcript: silences, filler words, and retakes, with timestamps.' },
        { id: 'yt-comment', name: 'Reply to comments', desc: 'Sorts comments into 4 groups, writes replies, and suggests comments to pin.' },
        { id: 'yt-plan', name: 'Upload schedule', desc: 'A one-week plan that fits your free time.' },
        { id: 'yt-viral', name: 'Find what is trending', desc: 'Videos that most outperform their own channel average in your niche.' },
        { id: 'yt-retention', name: 'Read retention', desc: 'From YouTube Studio data: at which second viewers leave and what to change.' },
        { id: 'yt-shorts', name: 'Cut into Shorts', desc: 'Parts of a long video that can become Shorts, with new opening lines.' },
        { id: 'yt-seo', name: 'Description and tags', desc: 'Description, useful tags, and keywords people search for.' },
        { id: 'yt-chapters', name: 'Video chapters', desc: 'Chapters from a transcript, following YouTube rules so they show up.' },
        { id: 'yt-audit', name: 'Channel audit', desc: 'Checks the whole channel and gives the single most important fix.' }
      ]
    },
    {
      id: 'antislop',
      title: 'Anti-slop',
      about: 'So AI-made design, writing, and code do not look generic. The core part is always read too.',
      by: 'anti-slop by Miqdad Badjuber, MIT license',
      baseUrl: 'https://raw.githubusercontent.com/miqdadbadjuber/anti-slop/main/skills/',
      coreId: 'antislop',
      items: [
        { id: 'antislop', name: 'Core', desc: 'Base rules for all design, writing, and code work.' },
        { id: 'antislop-ui', name: 'Interface', desc: 'Colors, layout, buttons, and motion.' },
        { id: 'antislop-copywriting', name: 'Writing', desc: 'Headlines, calls to action, tone, and honest numbers.' },
        { id: 'antislop-human', name: 'Accessible to everyone', desc: 'Color contrast, keyboard usable, and focus indicators.' },
        { id: 'antislop-layoutmobile', name: 'Clean on mobile', desc: 'Stays clean from phone screens to wide monitors.' },
        { id: 'antislop-code', name: 'Code comments', desc: 'Tidies comments in AI-generated code.' },
        { id: 'antislop-pixel', name: 'Match design size', desc: 'Measures a design from a screenshot or link into HTML and CSS.' }
      ]
    }
  ],
  skillTools: [
    { name: 'Remotion', url: 'https://github.com/remotion-dev/remotion', desc: 'Make videos with code, good for automated motion graphics.' },
    { name: 'HyperFrames', url: 'https://github.com/heygen-com/hyperframes', desc: 'Make videos from HTML pages, by HeyGen.' },
    { name: 'FFmpeg', url: 'https://github.com/FFmpeg/FFmpeg', desc: 'All-round video and audio tool: cut, join, convert, shrink.' },
    { name: 'Whisper', url: 'https://github.com/openai/whisper', desc: 'Turns speech into text for subtitles or transcripts, by OpenAI.' },
    { name: 'yt-dlp', url: 'https://github.com/yt-dlp/yt-dlp', desc: 'Download videos from YouTube and other sites. Use for your own or allowed videos.' }
  ],
  skillMineTitle: 'My skills',
  skillMineEmpty: 'No custom skills yet. Press "+ Skill" to save your own skill.',
  skillAdd: '+ Skill',
  skillNewTitle: 'Add skill',
  skillEditTitle: 'Edit skill',
  skillName: 'Name',
  skillNamePlaceholder: 'e.g. Competitor research',
  skillDescLabel: 'Short description',
  skillDescPlaceholder: 'What it is used for',
  skillContentLabel: 'Skill content (the prompt that gets copied)',
  skillContentPlaceholder: 'Paste your skill content here, e.g.: Read the skill rules at these links ...',
  skillSave: 'Save',
  skillEdit: 'Edit',
  skillDelete: 'Delete',
  skillSaved: (name) => `Skill ${name} saved.`,
  skillDeleted: (name) => `Skill ${name} deleted.`,
  skillSaveFail: 'Failed to save the skill. Try again.',
  skillRequired: 'Name and skill content are required.',
  skillSearchPlaceholder: 'Search skills...',
  skillSearchEmpty: 'No matching skills.',
  skillImport: 'Import',
  skillImportHint: 'Merge skills from a JSON file into My skills.',
  skillExport: 'Export',
  skillExportHint: 'Save your own skills to a JSON file.',
  skillImported: (n) => `${n} skills imported.`,
  skillExported: (n, path) => `${n} skills exported to ${path}`,
  skillImportFail: 'Failed to import skills. Make sure the JSON file is valid.',
  skillSend: 'Send',
  skillSendAll: 'Send all',
  skillSendPickTitle: 'Send to Muse account',
  skillSendSearch: 'Search accounts...',
  skillSendNoMatch: 'No accounts found.',
  skillSendEmpty: 'No accounts yet.',
  skillSendDisabledAsleep: 'Account is asleep',
  skillSendDisabledNotLoggedIn: 'Not logged in',
  skillSendFail: 'Failed to paste into the Muse chat box. Make sure the account tab is open on muse.ai.',
  quotaLockAccount: 'Lock account to this group',
  quotaLockPickAccount: 'Pick account',
  quotaLockDone: (account, proxy) => `${account} locked to proxy ${proxy}.`,
  quotaLockAllUsed: 'Every proxy in this group is in use. Pick a proxy, then overwrite the other account lock or share it:',
  quotaLockOverwrite: 'Overwrite',
  quotaLockShare: 'Share',
  quotaLockFailed: (reason) => `Failed to lock account (${reason}).`,
  quotaNeedsKey: 'This group API key needs to be entered again.',
  quotaRekey: 'Re-enter API key',
  quotaLastSynced: 'last synced',
  quotaDegraded: 'last known data, sync failed/stale',
  quotaRename: 'Rename',
  quotaRenameSave: 'Save',
  quotaRenameCancel: 'Cancel',
  quotaRenameLabel: 'Group name',
  mcpTitle: 'MCP & connectors',
  mcpExplain: 'MCP connects on the Muse account side, not inside MuseRoom. MuseRoom stores no MCP token and never bypasses official OAuth.',
  mcpBuiltin: 'Built-in Meta connectors: open Settings > Connectors inside that account chat. Remote MCP: fill this in and the connect prompt is pasted into the chosen account chat.',
  mcpName: 'MCP server name',
  mcpUrl: 'MCP URL (public https)',
  mcpUrlInvalid: 'Invalid URL.',
  mcpUrlHttps: 'URL must be https.',
  mcpUrlLocal: 'Local addresses cannot be reached by Muse from the cloud. Use a public https URL.',
  mcpAuth: 'Auth',
  mcpAuthOauth: 'OAuth (official sign-in)',
  mcpAuthKey: 'API key (via Secure Vault)',
  mcpAuthNone: 'No auth',
  mcpAccount: 'Target Muse account',
  mcpPaste: 'Paste connect prompt into chat',
  mcpAfterPaste: 'The prompt is only pasted, not sent. Check it in the chat box, then press Enter yourself. OAuth/API-key sign-in stays on Muse official flow.',
  mcpPasted: 'Connect prompt pasted into the target account chat. Check it, then press Enter.',
  linkOpenedExternal: (host) => `Link ${host} opened in your default browser.`,
  linkOpenFailed: (host) => `Failed to open link ${host} in the browser.`,
}


export const DICTS: Record<Language, Dict> = { id, en }

export function getDict(lang: Language): Dict {
  return DICTS[lang] ?? id
}
