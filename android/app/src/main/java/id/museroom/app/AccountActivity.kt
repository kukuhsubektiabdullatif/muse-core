package id.museroom.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.DownloadManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.ContentValues
import android.app.AlertDialog
import android.content.BroadcastReceiver
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Message
import android.os.Environment
import android.os.Process
import android.provider.MediaStore
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.SslErrorHandler
import android.net.http.SslError
import java.io.ByteArrayInputStream
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebStorage
import android.webkit.JavascriptInterface
import android.webkit.URLUtil
import android.webkit.WebViewClient
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.Toast
import androidx.core.content.FileProvider
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewFeature
import java.io.File
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * Satu akun Muse dalam prosesnya sendiri (:slotN di manifest).
 *
 * Sesi persisten: suffix direktori data per slot dipasang sebelum kelas
 * android.webkit apa pun disentuh, cookie diterima + pihak ketiga, dan
 * CookieManager.flush() dipanggil sesudah halaman selesai, saat pause,
 * dan sebelum tidur. URL chat terakhir per akun disimpan dan dipulihkan,
 * jadi keluar-masuk akun tidak kembali ke dashboard awal.
 *
 * Domain auth Meta/Muse (auth.meta.com, accounts.meta.com, OIDC, dll)
 * tetap di dalam WebView akun ini; hanya link eksternal lain yang dibuka
 * ke browser HP.
 */
abstract class AccountActivity(private val slot: Int) : Activity() {

    private var webView: WebView? = null
    private var forwarder: Forwarder? = null
    private var vpnTunnel: VpnTunnel? = null
    private var accountId: String = ""
    private var accountName: String = ""
    private var localCycle: Long = 0
    private var localToday: Long = 0
    private var localDay: String = ""
    private var state = Store.AccountState()
    private var localPort: Int = 0
    /** Jalur yang sedang terpasang di proses ini, untuk deteksi ganti jalur. */
    private var appliedRoute: String = ""
    /** True hanya sesudah jalur akun (VPN/proxy/tanpa proxy) terpasang.
     *  Sebelum itu halaman TIDAK boleh dimuat sama sekali: gagal VPN
     *  tidak boleh jatuh diam-diam ke jaringan HP. */
    @Volatile private var routeReady = false

    private var errorPanel: LinearLayout? = null
    private var returnBar: LinearLayout? = null
    private var returnBarText: android.widget.TextView? = null
    private var clearHistoryOnFinish = false
    private var lastInterceptAt = 0L
    private var emptyCheckToken = 0
    private var placeholder: FrameLayout? = null
    private var frameTick = 0
    private var loadingBar: ProgressBar? = null
    @Volatile private var foreground = false
    private val io = Executors.newSingleThreadExecutor()
    private val approvalHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private val seenApprovals = mutableSetOf<String>()
    private var pendingDecision: String = ""
    private var pendingApprovalId: String = ""
    private var approvalWatcherStarted = false
    private var liveTick = 0
    // Mesin transisi notif selesai: bekerja dan selesai sama-sama harus
    // terkonfirmasi dua pemantauan berturut-turut (jeda 4 detik) supaya
    // pill status yang berkedip tidak jadi notif palsu/spam.
    // Lampiran (tombol +) dan izin mikrofon/kamera halaman Muse.
    private var filePathCallback: ValueCallback<Array<Uri>>? = null
    private var cameraPhotoUri: Uri? = null
    private var cameraPhotoFile: File? = null
    private var pendingPermissionRequest: PermissionRequest? = null
    private var cameraVideoUri: Uri? = null
    private var cameraVideoFile: File? = null
    private var customView: View? = null
    private var customViewCallback: WebChromeClient.CustomViewCallback? = null
    private var accountRef: Account? = null
    private var ipLineRef: android.widget.TextView? = null
    private var lastReplyHash = ""
    private var lastReplyText = ""
    private var lastReplyNotifAt = 0L
    private var workingStreak = 0
    private var idleStreak = 0
    private var wasWorking = false
    private var lastDoneNotifAt = 0L

    private val sleepReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.getStringExtra(EXTRA_ACCOUNT_ID) != accountId) return
            if (intent.action == ACTION_SPEED_TEST) {
                // Tes kecepatan lewat jalur proses ini yang sudah terpasang,
                // supaya tidak menaikkan tunnel kedua untuk akun yang bangun.
                val port = if (routeReady) localPort else -1
                io.execute {
                    val result = if (port < 0) {
                        SpeedTest.Result(0.0, 0.0, -1, "", System.currentTimeMillis() / 1000,
                            appliedRoute, "jalur akun belum siap")
                    } else {
                        SpeedTest.run(port, appliedRoute)
                    }
                    Store.writeSpeed(this@AccountActivity, accountId, result)
                }
                return
            }
            if (intent.action == ACTION_CLEAR_SESSION) {
                // Hapus akun: bersihkan sesi slot ini sebelum proses tidur,
                // supaya akun berikutnya di slot sama tidak mewarisi login.
                webView?.apply { clearCache(true); clearHistory(); clearFormData() }
                WebStorage.getInstance().deleteAllData()
                state = state.copy(lastUrl = "", exitIp = "", awake = false)
                persistState()
                CookieManager.getInstance().removeAllCookies {
                    CookieManager.getInstance().flush()
                    sleepNow()
                }
            } else {
                sleepNow()
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Palette.init(this)
        accountId = intent.getStringExtra(EXTRA_ACCOUNT_ID).orEmpty()
        accountName = intent.getStringExtra(EXTRA_ACCOUNT_NAME).orEmpty()
        pendingDecision = intent.getStringExtra(Approvals.EXTRA_DECISION).orEmpty()
        pendingApprovalId = intent.getStringExtra(Approvals.EXTRA_APPROVAL_ID).orEmpty()
        Approvals.liveInstances[slot] = this

        // Wajib sebelum WebView/CookieManager apa pun di proses ini.
        try {
            WebView.setDataDirectorySuffix("slot$slot")
        } catch (e: Exception) {
            // Proses yang sama dibuka lagi: suffix sudah terpasang.
        }
        CookieManager.getInstance().setAcceptCookie(true)

        val filter = IntentFilter().apply { addAction(ACTION_SLEEP); addAction(ACTION_CLEAR_SESSION); addAction(ACTION_SPEED_TEST) }
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(sleepReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag")
            registerReceiver(sleepReceiver, filter)
        }

        val data = Store.load(this)
        val account = data.accounts.firstOrNull { it.id == accountId }
        accountRef = account
        val vpn = data.vpns.firstOrNull { it.id == account?.vpnId }
        val noProxy = vpn == null && account?.noProxy == true
        appliedRoute = when {
            vpn != null -> "vpn:" + vpn.id
            noProxy -> "tanpa-proxy"
            else -> account?.proxyId.orEmpty()
        }
        val proxy = if (noProxy || vpn != null) null
            else data.proxies.firstOrNull { it.id == account?.proxyId }
        val group = data.groups.firstOrNull { it.id == proxy?.groupId }

        val saved = Store.readUsage(this, accountId)
        localDay = today()
        if (saved != null) {
            localCycle = saved.first
            localToday = if (saved.third == localDay) saved.second else 0
        }
        val prevState = Store.readState(this, accountId)
        state = prevState.copy(
            lastOpenedUnix = System.currentTimeMillis() / 1000,
            awake = true,
            awakeSinceUnix = if (prevState.awake && prevState.awakeSinceUnix > 0)
                prevState.awakeSinceUnix else System.currentTimeMillis() / 1000,
        )
        persistState()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }

        // Kepala chat satu baris sempit setinggi notif bar (40dp dikunci):
        // kembali, panah + avatar pengalih akun, nama+sisa/IP ringkas,
        // muat ulang, menu. Tidak pernah membungkus / menambah tinggi.
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(2), 0, dp(2), 0)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(40)
            )
        }
        header.addView(smallIconButton(this, "‹", "Kembali ke beranda") { goHome() })
        val accounts = data.accounts
        val idx = accounts.indexOfFirst { it.id == accountId }
        if (accounts.size > 1 && idx >= 0) {
            // Strip akun: maks 4 avatar tampil (4 x 28dp + intipan avatar
            // berikutnya), sisanya digulir. Panah HANYA menggulir strip,
            // tidak pernah pindah akun; pindah akun ketuk avatarnya.
            val stripScroll = HorizontalScrollView(this).apply {
                isHorizontalScrollBarEnabled = false
                layoutParams = LinearLayout.LayoutParams(
                    if (accounts.size > 4) dp(116)
                    else ViewGroup.LayoutParams.WRAP_CONTENT, dp(40)
                )
            }
            val strip = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
            accounts.forEach { a ->
                strip.addView(museAvatar(this, a.id, 24).apply {
                    alpha = if (a.id == accountId) 1f else 0.45f
                    contentDescription = "Buka akun ${a.name}"
                    isClickable = true
                    (layoutParams as LinearLayout.LayoutParams).apply {
                        leftMargin = dp(2); rightMargin = dp(2)
                    }
                    setOnClickListener { if (a.id != accountId) switchAccount(a) }
                })
            }
            stripScroll.addView(strip)
            if (accounts.size > 4) {
                val leftArrow = smallIconButton(this, "◀", "Gulir daftar akun ke kiri") {
                    stripScroll.smoothScrollBy(-dp(112), 0)
                }
                val rightArrow = smallIconButton(this, "▶", "Gulir daftar akun ke kanan") {
                    stripScroll.smoothScrollBy(dp(112), 0)
                }
                fun refreshArrows() {
                    val maxScroll = (strip.width - stripScroll.width).coerceAtLeast(0)
                    leftArrow.alpha = if (stripScroll.scrollX > 0) 1f else 0.3f
                    rightArrow.alpha =
                        if (stripScroll.scrollX < maxScroll) 1f else 0.3f
                }
                stripScroll.setOnScrollChangeListener { _, _, _, _, _ -> refreshArrows() }
                header.addView(leftArrow)
                header.addView(stripScroll)
                header.addView(rightArrow)
                // Akun aktif selalu terlihat di jendela 4.
                stripScroll.post {
                    val target = (idx * dp(28) - dp(42)).coerceAtLeast(0)
                    stripScroll.scrollTo(target, 0)
                    refreshArrows()
                }
            } else {
                header.addView(stripScroll)
            }
        }
        val titles = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f)
                .apply { leftMargin = dp(6) }
        }
        titles.addView(title(this, accountName.ifBlank { "Akun slot $slot" }, 14f).apply {
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        val pillText = if (group != null && group.officialOk && group.quotaBytes > 0) {
            "sisa ${fmtBytes(group.remainingBytes())}"
        } else if (group != null) {
            "kuota belum terbaca"
        } else if (vpn != null) {
            "VPN ${vpn.name}"
        } else if (noProxy) {
            "Jaringan HP"
        } else {
            "belum dikunci"
        }
        val ipLine = body(
            this,
            pillText + if (state.exitIp.isNotBlank()) " · IP ${state.exitIp}" else " · IP …" +
                " · " + LocaleProfile.shortLabel(account, state.exitCountry),
            muted = true, size = 11f,
        ).apply {
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
        }
        titles.addView(ipLine)
        ipLineRef = ipLine
        header.addView(titles)
        header.addView(smallIconButton(this, "↻", "Muat ulang") {
            if (routeReady) { hideError(); webView?.reload() }
            else recreate()
        })
        header.addView(smallIconButton(this, "⋮", "Menu chat") { chatMenu() })
        root.addView(header)

        // Bilah pulang halaman asing: muncul hanya saat halaman di luar
        // Muse/auth tampil di ruangan ini (mis. nyangkut di github.com
        // sesudah alur hubungkan). Kepala chat tetap 40dp.
        returnBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Palette.SELECTED_BG)
            setPadding(dp(10), dp(2), dp(6), dp(2))
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(38)
            )
        }
        returnBarText = body(this, "", size = 12f).apply {
            maxLines = 1
            ellipsize = android.text.TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(0,
                ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        returnBar?.addView(returnBarText)
        returnBar?.addView(android.widget.Button(this).apply {
            text = "Kembali ke Muse"
            isAllCaps = false
            textSize = 12f
            setTextColor(Palette.ON_PILL)
            background = android.graphics.drawable.GradientDrawable().apply {
                setColor(Palette.PILL); cornerRadius = dp(16).toFloat()
            }
            minHeight = dp(32); minimumHeight = dp(32)
            setPadding(dp(10), 0, dp(10), 0)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(32)
            ).apply { rightMargin = dp(6) }
            setOnClickListener { returnToMuse() }
        })
        returnBar?.addView(android.widget.Button(this).apply {
            text = "Buka di browser"
            isAllCaps = false
            textSize = 12f
            setTextColor(Palette.TEXT)
            background = null
            minHeight = dp(32); minimumHeight = dp(32)
            setPadding(dp(6), 0, dp(6), 0)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, dp(32)
            )
            setOnClickListener { openForeignInBrowser() }
        })
        root.addView(returnBar)

        loadingBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            visibility = View.INVISIBLE
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3))
        }
        root.addView(loadingBar)

        val frame = FrameLayout(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }

        val wv = WebView(this).apply {
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            @Suppress("DEPRECATION")
            settings.databaseEnabled = true
            settings.cacheMode = WebSettings.LOAD_DEFAULT
            settings.mediaPlaybackRequiresUserGesture = false
            settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            settings.setSupportMultipleWindows(true)
            settings.javaScriptCanOpenWindowsAutomatically = true
            // Geolokasi tetap mati permanen: GPS asli = kebocoran lokasi
            // yang bertentangan dengan IP jalur akun.
            @Suppress("DEPRECATION")
            settings.setGeolocationEnabled(false)
            addJavascriptInterface(DownloadBridge(), "MuseRoomDownload")
            addJavascriptInterface(ShareBridge(), "MuseRoomShare")
            setDownloadListener { url, userAgent, contentDisposition, mimeType, _ ->
                handleDownload(url, userAgent, contentDisposition, mimeType)
            }
            webChromeClient = object : WebChromeClient() {
                override fun onProgressChanged(view: WebView, newProgress: Int) {
                    loadingBar?.progress = newProgress
                    loadingBar?.visibility = if (newProgress in 1..99) View.VISIBLE else View.INVISIBLE
                }

                // Tombol + / lampiran: tanpa ini ketukan + diam saja.
                // Pemilih berkas mengikuti tipe & multi-pilih halaman;
                // kamera ditawarkan bila halaman menerima gambar atau
                // meminta capture. Batal mengembalikan null (tidak
                // menggantung halaman).
                override fun onShowFileChooser(
                    webView: WebView,
                    filePathCallback: ValueCallback<Array<Uri>>,
                    fileChooserParams: FileChooserParams
                ): Boolean {
                    this@AccountActivity.filePathCallback?.onReceiveValue(null)
                    this@AccountActivity.filePathCallback = filePathCallback
                    cameraPhotoUri = null; cameraPhotoFile = null
                    cameraVideoUri = null; cameraVideoFile = null
                    val accepts = fileChooserParams.acceptTypes.filter { it.isNotBlank() }
                    val any = accepts.isEmpty() || accepts.any { it == "*/*" }
                    val wantsImage = any || accepts.any { it.startsWith("image/") }
                    val wantsVideo = any || accepts.any { it.startsWith("video/") }
                    val multi = fileChooserParams.mode == FileChooserParams.MODE_OPEN_MULTIPLE
                    // Menu 4 pilihan persis aplikasi Muse asli:
                    // Kamera, Foto, Video, File (yang cocok saja).
                    // Menu + aplikasi Muse itu UI native, bukan bagian
                    // halaman web, jadi tidak bisa diaktifkan dari
                    // WebView; popup kecil melayang ini meniru tampilannya.
                    val choices = mutableListOf<PopupItem>()
                    if (wantsImage || fileChooserParams.isCaptureEnabled)
                        choices += PopupItem("Kamera", "camera")
                    if (wantsImage) choices += PopupItem("Foto", "photo")
                    if (wantsVideo) choices += PopupItem("Video", "video")
                    choices += PopupItem("File", "file")
                    if (choices.size == 1) {
                        launchAttachment(choices[0].label, multi, accepts)
                        return true
                    }
                    attachmentPopup(
                        this@AccountActivity, webView, choices,
                        onCancel = { cancelFileChooser() }
                    ) { which -> launchAttachment(choices[which].label, multi, accepts) }
                    return true
                }

                // Mikrofon/kamera halaman (getUserMedia): tanpa ini
                // Muse menampilkan "Akses mikrofon diblokir". Izin
                // Android diminta saat pertama dipakai; hanya sumber
                // yang diminta halaman dan diizinkan yang diberikan.
                override fun onPermissionRequest(request: PermissionRequest) {
                    runOnUiThread {
                        val needed = mutableListOf<String>()
                        for (res in request.resources) {
                            val perm = when (res) {
                                PermissionRequest.RESOURCE_AUDIO_CAPTURE ->
                                    Manifest.permission.RECORD_AUDIO
                                PermissionRequest.RESOURCE_VIDEO_CAPTURE ->
                                    Manifest.permission.CAMERA
                                else -> null
                            }
                            if (perm != null &&
                                checkSelfPermission(perm) !=
                                    PackageManager.PERMISSION_GRANTED) {
                                needed.add(perm)
                            }
                        }
                        if (needed.isEmpty()) {
                            grantPagePermissions(request)
                        } else {
                            pendingPermissionRequest?.deny()
                            pendingPermissionRequest = request
                            requestPermissions(
                                needed.toTypedArray(), REQ_MEDIA_PERMISSION
                            )
                        }
                    }
                }

                override fun onPermissionRequestCanceled(request: PermissionRequest) {
                    if (pendingPermissionRequest === request) {
                        pendingPermissionRequest = null
                    }
                }

                // Video layar penuh.
                override fun onShowCustomView(
                    view: View, callback: WebChromeClient.CustomViewCallback
                ) {
                    if (customView != null) { callback.onCustomViewHidden(); return }
                    customView = view
                    customViewCallback = callback
                    val decor = window.decorView as FrameLayout
                    decor.addView(view, FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT))
                    @Suppress("DEPRECATION")
                    window.decorView.systemUiVisibility =
                        View.SYSTEM_UI_FLAG_FULLSCREEN or
                        View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                        View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                }

                override fun onHideCustomView() {
                    val v = customView ?: return
                    (window.decorView as FrameLayout).removeView(v)
                    customView = null
                    customViewCallback?.onCustomViewHidden()
                    customViewCallback = null
                    @Suppress("DEPRECATION")
                    window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_VISIBLE
                }

                // Link target=_blank / window.open (termasuk connect OAuth):
                // tangkap URL-nya dan terapkan kebijakan link yang sama.
                override fun onCreateWindow(
                    view: WebView, isDialog: Boolean, isUserGesture: Boolean,
                    resultMsg: Message
                ): Boolean {
                    val temp = WebView(this@AccountActivity)
                    // Menu Unduh halaman sering membuka link file di
                    // jendela baru; tanpa listener ini unduhannya diam.
                    temp.setDownloadListener { url, ua, cd, mime, _ ->
                        handleDownload(url, ua, cd, mime)
                        temp.destroy()
                    }
                    temp.webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(
                            v: WebView, request: WebResourceRequest
                        ): Boolean {
                            if (routeReady && !handleLink(request.url)) {
                                webView?.loadUrl(request.url.toString())
                            }
                            temp.destroy()
                            return true
                        }
                    }
                    val transport = resultMsg.obj as WebView.WebViewTransport
                    transport.webView = temp
                    resultMsg.sendToTarget()
                    return true
                }
            }
            webViewClient = object : WebViewClient() {
                override fun onPageStarted(view: WebView, url: String, favicon: android.graphics.Bitmap?) {
                    updateForeignBar(url)
                    if (isMuseOrAuthHost(hostOf(url))) injectLocale(view)
                }

                // Cegat redirect server ke halaman asing tak dikenal:
                // shouldOverrideUrlLoading hanya menjaga klik, redirect
                // 302 lolos ke dalam ruangan (akar bug nyangkut GitHub).
                // Alur auth/connect yang dikenal (github.com dll) tetap
                // di dalam dengan bilah pulang tampil; asing tak dikenal
                // dibuka di browser HP dan halaman Muse dipulihkan.
                override fun shouldInterceptRequest(
                    view: WebView, request: WebResourceRequest
                ): WebResourceResponse? {
                    if (!routeReady || !request.isForMainFrame) return null
                    if (!request.method.equals("GET", true)) return null
                    val url = request.url
                    val scheme = url.scheme?.lowercase().orEmpty()
                    val host = url.host.orEmpty().lowercase()
                    if (scheme == "http" && isTrusted(host)) {
                        // http tepercaya dinaikkan ke https.
                        val upgraded = url.buildUpon().scheme("https").build()
                        runOnUiThread { webView?.loadUrl(upgraded.toString()) }
                        return emptyResponse()
                    }
                    if (scheme != "https" && scheme != "http") return null
                    if (isMuseOrAuthHost(host) || isConnectHost(host)) return null
                    val now = System.currentTimeMillis()
                    val openBrowser = now - lastInterceptAt > 10_000
                    lastInterceptAt = now
                    runOnUiThread {
                        if (openBrowser) {
                            try {
                                startActivity(Intent(Intent.ACTION_VIEW, url))
                                Toast.makeText(this@AccountActivity,
                                    "Link $host dibuka di browser",
                                    Toast.LENGTH_SHORT).show()
                            } catch (e: Exception) { }
                        }
                        returnToMuse()
                    }
                    return emptyResponse()
                }

                override fun shouldOverrideUrlLoading(
                    view: WebView, request: WebResourceRequest
                ): Boolean = handleLink(request.url)

                override fun onPageFinished(view: WebView, url: String) {
                    updateForeignBar(url)
                    if (isMuseHost(hostOf(url))) {
                        // Sudah pulang: bilah asing dan panel error hilang.
                        returnBar?.visibility = View.GONE
                        hideError()
                    }
                    if (clearHistoryOnFinish && isMuseHost(hostOf(url))) {
                        clearHistoryOnFinish = false
                        view.clearHistory()
                    }
                    checkEmptyPage(view, url)
                    loadingBar?.visibility = View.INVISIBLE
                    placeholder?.animate()?.alpha(0f)?.setDuration(250)?.withEndAction {
                        placeholder?.visibility = View.GONE
                    }?.start()
                    rememberUrl(url)
                    CookieManager.getInstance().flush()
                    startApprovalWatcher()
                    if (isMuseOrAuthHost(hostOf(url))) injectPageFixes(view)
                    if (isMuseHost(hostOf(url))) pollLive()
                }

                override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                    rememberUrl(url)
                    updateForeignBar(url)
                }

                override fun onReceivedSslError(
                    view: WebView, handler: SslErrorHandler, error: SslError
                ) {
                    // Sertifikat bermasalah: batalkan, JANGAN pernah proceed.
                    handler.cancel()
                    if (isForeignUrl(view.url)) {
                        // Error halaman asing: cukup bilah pulang, panel
                        // besar hanya menutupi jalan keluarnya.
                        hideError()
                        updateForeignBar(view.url)
                    } else {
                        showError(
                            "Sertifikat halaman ini bermasalah, halaman tidak " +
                                "dimuat demi keamanan. Kembali ke Muse atau coba lagi."
                        )
                    }
                }

                override fun onReceivedHttpError(
                    view: WebView, request: WebResourceRequest,
                    errorResponse: WebResourceResponse
                ) {
                    if (request.isForMainFrame && errorResponse.statusCode >= 400) {
                        if (isForeignUrl(request.url.toString())) {
                            hideError()
                            updateForeignBar(request.url.toString())
                        } else {
                            showError(
                                "Halaman menjawab error ${errorResponse.statusCode}. " +
                                    "Coba lagi, atau kembali ke Muse."
                            )
                        }
                    }
                }

                override fun onRenderProcessGone(
                    view: WebView, detail: android.webkit.RenderProcessGoneDetail
                ): Boolean {
                    // Renderer mati = layar putih permanen. Buat ulang
                    // ruangan ini; sesi + URL terakhir Muse tetap.
                    recreate()
                    return true
                }

                override fun onReceivedError(
                    view: WebView, request: WebResourceRequest, error: WebResourceError
                ) {
                    if (request.isForMainFrame) {
                        if (isForeignUrl(request.url.toString())) {
                            hideError()
                            updateForeignBar(request.url.toString())
                        } else {
                            showError(
                                "Halaman tidak termuat (${error.description}). " +
                                    "Periksa koneksi atau proxy akun ini, lalu coba lagi."
                            )
                        }
                    }
                }
            }
        }
        wv.visibility = View.INVISIBLE
        webView = wv
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)
        frame.addView(wv)

        // Placeholder frame terakhir akun ini + avatar/nama menyambung,
        // supaya pindah akun tidak terasa membuka aplikasi baru dari
        // layar kosong. Hilang memudar begitu halaman selesai dimuat.
        placeholder = FrameLayout(this).apply {
            setBackgroundColor(Palette.BG)
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
            val frameFile = Store.frameFile(this@AccountActivity, accountId)
            if (frameFile.exists()) {
                addView(android.widget.ImageView(this@AccountActivity).apply {
                    setImageBitmap(android.graphics.BitmapFactory.decodeFile(frameFile.absolutePath))
                    scaleType = android.widget.ImageView.ScaleType.FIT_CENTER
                    alpha = 0.55f
                    layoutParams = FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
                    )
                })
            }
            val center = LinearLayout(this@AccountActivity).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                layoutParams = FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT,
                    Gravity.CENTER
                )
            }
            center.addView(museAvatar(this@AccountActivity, accountId, 72).apply {
                (layoutParams as LinearLayout.LayoutParams).gravity = Gravity.CENTER_HORIZONTAL
            })
            center.addView(spacer(this@AccountActivity, 10))
            center.addView(title(this@AccountActivity, accountName, 18f).apply {
                gravity = Gravity.CENTER
            })
            center.addView(body(this@AccountActivity, "Menyambung…", muted = true, size = 13f).apply {
                gravity = Gravity.CENTER
            })
            addView(center)
        }
        frame.addView(placeholder)

        errorPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(dp(24), dp(24), dp(24), dp(24))
            setBackgroundColor(Palette.BG)
            visibility = View.GONE
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
        }
        frame.addView(errorPanel)
        root.addView(frame)
        setContentView(root)

        fun beginLoad() {
            // Pasang jalur akun ini dulu, baru muat chat terakhirnya.
            if (vpn != null) {
                ipLine.text = "VPN ${vpn.name} · menyambung…"
                io.execute {
                    try {
                        val conf = Crypto.unseal(vpn.sealedConf)
                            ?: throw IllegalStateException(
                                "Konfigurasi VPN akun ini tidak terbaca. Impor ulang berkas .conf-nya di beranda."
                            )
                        val tunnel = VpnTunnel(this, accountId)
                        vpnTunnel = tunnel
                        val tunnelPort = tunnel.start(conf)
                        val fwd = Forwarder("127.0.0.1", tunnelPort, "", "") { n ->
                            localCycle += n
                            if (today() != localDay) { localDay = today(); localToday = 0 }
                            localToday += n
                        }
                        forwarder = fwd
                        localPort = fwd.start()
                        applyProxyOverride(localPort) {
                            runOnUiThread {
                                readyLoad(wv)
                                checkExitIp(localPort, ipLine)
                            }
                        }
                    } catch (e: Exception) {
                        runOnUiThread {
                            routeReady = false
                            wv.stopLoading()
                            wv.visibility = View.INVISIBLE
                            ipLine.text = "VPN ${vpn.name} gagal"
                            showError(
                                (e.message ?: "Tunnel VPN gagal mulai.") +
                                    " Periksa berkas .conf dan koneksi HP, lalu coba lagi, " +
                                    "atau ganti jalur akun ini."
                            )
                        }
                    }
                }
            } else if (proxy != null) {
                val password = Crypto.unseal(proxy.sealedPassword)
                if (password == null) {
                    ipLine.text = "password proxy tidak terbaca"
                    showError(
                        "Password proxy akun ini tidak terbaca. Kembali ke beranda, " +
                            "lalu tambah ulang proxynya atau ganti proxy."
                    )
                    return
                }
                val fwd = Forwarder(proxy.host, proxy.port, proxy.username, password) { n ->
                    localCycle += n
                    if (today() != localDay) { localDay = today(); localToday = 0 }
                    localToday += n
                }
                forwarder = fwd
                localPort = fwd.start()
                applyProxyOverride(localPort) {
                    runOnUiThread {
                        readyLoad(wv)
                        checkExitIp(localPort, ipLine)
                    }
                }
            } else {
                // Tanpa proxy: bersihkan override proses ini dulu (bisa
                // sisa jalur proxy sebelumnya), baru muat lewat jaringan/
                // VPN HP apa adanya. Pemakaian lokal tidak dihitung di
                // jalur ini karena tidak lewat forwarder.
                ipLine.text = "tanpa proxy · IP …"
                clearProxyOverride {
                    runOnUiThread {
                        readyLoad(wv)
                        checkExitIp(0, ipLine)
                    }
                }
            }
        }

        // Slot bekas akun lain (mis. akun lama dihapus saat tidurnya):
        // bersihkan sesi warisan dulu sebelum memuat apa pun.
        val owner = Store.readSlotOwner(this, slot)
        if (owner.isNotBlank() && owner != accountId) {
            wv.clearCache(true); wv.clearHistory(); wv.clearFormData()
            WebStorage.getInstance().deleteAllData()
            state = state.copy(lastUrl = "", exitIp = "")
            CookieManager.getInstance().removeAllCookies {
                CookieManager.getInstance().flush()
                Store.writeSlotOwner(this, slot, accountId)
                beginLoad()
            }
        } else {
            Store.writeSlotOwner(this, slot, accountId)
            beginLoad()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        val id = intent.getStringExtra(EXTRA_ACCOUNT_ID).orEmpty()
        if (id.isNotBlank() && id != accountId) {
            recreate()
            return
        }
        // Akun sama dibuka lagi: cukup ke depan, jangan muat ulang dari
        // awal, kecuali jalurnya diganti dari beranda (proxy <-> tanpa
        // proxy) selagi proses ini hidup. Override lama harus diganti.
        val account = Store.load(this).accounts.firstOrNull { it.id == accountId }
        val route = when {
            !account?.vpnId.isNullOrBlank() -> "vpn:" + account!!.vpnId
            account?.noProxy == true -> "tanpa-proxy"
            else -> account?.proxyId.orEmpty()
        }
        if (route != appliedRoute) recreate()
    }

    private fun isTrusted(host: String): Boolean {
        val domains = listOf(
            "muse.ai", "meta.ai", "meta.com", "facebook.com", "fb.com",
            "instagram.com", "google.com", "apple.com", "microsoft.com",
            "live.com", "whatsapp.com",
        )
        return domains.any { host == it || host.endsWith(".$it") }
    }

    private fun isRestorable(url: String): Boolean {
        val uri = Uri.parse(url)
        val host = uri.host.orEmpty().lowercase()
        if (uri.scheme != "https") return false
        if (!(host == "muse.ai" || host.endsWith(".muse.ai") ||
                host == "meta.ai" || host.endsWith(".meta.ai"))) return false
        // URL callback/auth sekali pakai tidak boleh disimpan/dipulihkan:
        // sesudah alur selesai alamat itu 404 dan ruangan nyangkut.
        val path = uri.path.orEmpty().lowercase()
        if (path.contains("callback") || path.contains("/oauth") ||
            path.contains("/auth/")) return false
        if (uri.getQueryParameter("code") != null ||
            uri.getQueryParameter("state") != null) return false
        return true
    }

    private fun hostOf(url: String?): String =
        try { Uri.parse(url.orEmpty()).host.orEmpty().lowercase() }
        catch (e: Exception) { "" }

    private fun isMuseHost(host: String): Boolean =
        host == "muse.ai" || host.endsWith(".muse.ai") ||
            host == "meta.ai" || host.endsWith(".meta.ai")

    /** Host login/auth tepercaya: tetap di dalam tanpa bilah pulang. */
    private fun isMuseOrAuthHost(host: String): Boolean {
        if (isMuseHost(host)) return true
        if (host == "meta.com" || host.endsWith(".meta.com")) return true
        val authHosts = listOf(
            "accounts.google.com", "appleid.apple.com",
            "login.microsoftonline.com", "login.live.com",
            "accounts.facebook.com", "www.facebook.com",
            "www.instagram.com", "accounts.instagram.com",
        )
        return host in authHosts
    }

    /** Penyedia connect/OAuth dikenal: boleh di dalam (alur hubungkan
     *  harus bisa selesai) TETAPI bilah pulang tetap tampil selama di
     *  sana, jadi nyangkut tidak bisa lagi. */
    private fun isConnectHost(host: String): Boolean {
        val domains = listOf(
            "github.com", "gitlab.com", "notion.so", "notion.com",
            "slack.com", "linear.app", "atlassian.net", "vercel.com",
            "netlify.com", "supabase.co", "supabase.com", "cloudflare.com",
            "canva.com", "figma.com", "dropbox.com", "box.com",
            "stripe.com", "shopify.com", "wordpress.com", "discord.com",
            "telegram.org", "spotify.com", "linkedin.com", "x.com",
            "twitter.com", "youtube.com", "google.com", "apple.com",
            "microsoft.com", "live.com", "facebook.com", "fb.com",
            "instagram.com", "whatsapp.com",
        )
        return domains.any { host == it || host.endsWith(".$it") }
    }

    private fun isForeignUrl(url: String?): Boolean {
        val host = hostOf(url)
        if (host.isBlank()) return false
        val scheme = try { Uri.parse(url.orEmpty()).scheme?.lowercase() }
            catch (e: Exception) { null }
        if (scheme != "http" && scheme != "https") return false
        return !isMuseOrAuthHost(host)
    }

    private fun updateForeignBar(url: String?) {
        val bar = returnBar ?: return
        if (isForeignUrl(url)) {
            returnBarText?.text = "Kamu di ${hostOf(url)}"
            bar.visibility = View.VISIBLE
        } else {
            bar.visibility = View.GONE
        }
    }

    /** Jalan pulang yang tidak pernah hilang: SELALU halaman utama
     *  muse.ai, bukan URL terakhir (bisa callback hubungkan yang
     *  sudah 404 dan membuat nyangkut). Riwayat asing dibersihkan
     *  sesudah pulang supaya Back tidak balik ke situs asing. */
    private fun returnToMuse() {
        if (!routeReady) { recreate(); return }
        hideError()
        returnBar?.visibility = View.GONE
        clearHistoryOnFinish = true
        state = state.copy(lastUrl = "https://muse.ai")
        persistState()
        webView?.stopLoading()
        webView?.loadUrl("https://muse.ai")
    }

    private fun openForeignInBrowser() {
        val url = webView?.url ?: return
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: Exception) {
            Toast.makeText(this, "Browser tidak bisa membuka link itu",
                Toast.LENGTH_SHORT).show()
        }
    }

    private fun emptyResponse(): WebResourceResponse = WebResourceResponse(
        "text/html", "utf-8", ByteArrayInputStream(ByteArray(0))
    )

    /** Halaman selesai muat tapi kosong (putih diam): tampilkan bilah
     *  pulang supaya pengguna tidak mengira nyangkut tanpa jalan keluar. */
    private fun checkEmptyPage(view: WebView, url: String) {
        val token = ++emptyCheckToken
        approvalHandler.postDelayed({
            if (token != emptyCheckToken) return@postDelayed
            if (webView?.url != url) return@postDelayed
            view.evaluateJavascript(
                "(function(){var t=(document.body&&document.body.innerText||'').trim();" +
                    "return t.length+'|'+(document.title||'').length;})()"
            ) { raw ->
                try {
                    val text = org.json.JSONTokener(raw ?: "\"\"")
                        .nextValue().toString()
                    val parts = text.split("|")
                    val bodyLen = parts.getOrNull(0)?.toIntOrNull() ?: 1
                    val titleLen = parts.getOrNull(1)?.toIntOrNull() ?: 1
                    if (bodyLen == 0 && titleLen == 0 && webView?.url == url) {
                        returnBarText?.text = "Halaman kosong"
                        returnBar?.visibility = View.VISIBLE
                    }
                } catch (e: Exception) { }
            }
        }, 3000)
    }

    private fun rememberUrl(url: String) {
        if (isRestorable(url) && url != state.lastUrl) {
            state = state.copy(lastUrl = url)
            persistState()
        }
    }

    /** Satu-satunya pintu memuat halaman awal: jalur sudah terpasang. */
    private fun readyLoad(wv: WebView) {
        routeReady = true
        state = state.copy(forwarderPort = localPort)
        persistState()
        hideError()
        wv.visibility = View.VISIBLE
        val preset = LocaleProfile.effective(accountRef, state.exitCountry)
        val headers = if (preset != null)
            mapOf("Accept-Language" to preset.language + "," + preset.language.substringBefore('-') + ";q=0.9")
            else emptyMap()
        wv.loadUrl(state.lastUrl.takeIf { isRestorable(it) } ?: "https://muse.ai", headers)
    }

    private fun showError(message: String) {
        val panel = errorPanel ?: return
        panel.removeAllViews()
        panel.addView(title(this, "Ada yang tersendat", 18f))
        panel.addView(spacer(this, 8))
        panel.addView(body(this, message, muted = true))
        panel.addView(spacer(this, 16))
        panel.addView(accentButton(this, "Coba lagi") {
            // Ulangi dari pemasangan jalur, bukan memuat halaman langsung:
            // memuat langsung saat VPN gagal = bocor ke jaringan HP.
            if (routeReady) {
                hideError()
                if (isForeignUrl(webView?.url)) {
                    returnToMuse()
                } else {
                    val url = webView?.url?.takeIf { it.startsWith("http") }
                        ?: state.lastUrl.takeIf { isRestorable(it) }
                        ?: "https://muse.ai"
                    webView?.loadUrl(url)
                }
            } else {
                recreate()
            }
        })
        panel.addView(spacer(this, 8))
        panel.addView(ghostButton(this, "Kembali ke Muse") { returnToMuse() })
        panel.addView(spacer(this, 8))
        panel.addView(ghostButton(this, "Ganti jalur") { pickRouteInChat() })
        panel.visibility = View.VISIBLE
    }

    private fun hideError() {
        errorPanel?.visibility = View.GONE
    }



    /** Buka akun sebelah di ruangannya sendiri, sesi tetap, tanpa login ulang. */
    private fun switchAccount(target: Account) {
        persistAll()
        val cls = when (target.slot) {
            1 -> Slot1Activity::class.java
            2 -> Slot2Activity::class.java
            3 -> Slot3Activity::class.java
            4 -> Slot4Activity::class.java
            5 -> Slot5Activity::class.java
            6 -> Slot6Activity::class.java
            7 -> Slot7Activity::class.java
            else -> Slot8Activity::class.java
        }
        startActivity(Intent(this, cls).apply {
            putExtra(EXTRA_ACCOUNT_ID, target.id)
            putExtra(EXTRA_ACCOUNT_NAME, target.name)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        })
        @Suppress("DEPRECATION")
        overridePendingTransition(android.R.anim.fade_in, android.R.anim.fade_out)
    }

    private fun chatMenu() {
        val items = arrayOf("Kembali ke Muse", "Ganti jalur (proxy/VPN)", "Zona waktu & bahasa", "Pasang MCP", "Log persetujuan")
        optionDialog(
            this, accountName.ifBlank { "Chat" },
            items.map { DialogOption(it) }
        ) { which ->
                when (items[which]) {
                    "Kembali ke Muse" -> returnToMuse()
                    "Ganti jalur (proxy/VPN)" -> pickRouteInChat()
                    "Zona waktu & bahasa" -> localeDialogInChat()
                    "Pasang MCP" -> mcpDialog()
                    "Log persetujuan" -> AlertDialog.Builder(this)
                        .setTitle("Log persetujuan")
                        .setMessage(Approvals.decisionLog(this))
                        .setPositiveButton("Tutup", null)
                        .show()
                }
        }
    }

    /**
     * Kebijakan klik link: Muse/auth/login tetap di WebView akun ini
     * (return false), http/https luar dibuka di browser HP tanpa
     * mengganti chat, skema berbahaya ditolak.
     */
    private fun handleLink(url: Uri): Boolean {
        if (!routeReady) return true
        val scheme = url.scheme?.lowercase().orEmpty()
        if (scheme in setOf("tel", "mailto", "sms", "smsto", "geo")) {
            try {
                startActivity(Intent(Intent.ACTION_VIEW, url))
            } catch (e: Exception) {
                Toast.makeText(this, "Tidak ada aplikasi untuk link $scheme", Toast.LENGTH_SHORT).show()
            }
            return true
        }
        if (scheme != "http" && scheme != "https") {
            Toast.makeText(this, "Link $scheme ditolak", Toast.LENGTH_SHORT).show()
            return true
        }
        val host = url.host.orEmpty().lowercase()
        if (scheme == "http" && (isTrusted(host) || isConnectHost(host))) {
            webView?.loadUrl(url.buildUpon().scheme("https").build().toString())
            return true
        }
        if (isTrusted(host)) {
            // Link lampiran/file Muse diunduh lewat link langsungnya
            // (streaming native cookie+jalur akun), bukan dinavigasi
            // sebagai halaman: navigasi ke alamat file berakhir
            // halaman kosong/error dan unduhan tidak pernah mulai.
            if (isFileLink(url)) {
                handleDownload(url.toString(),
                    webView?.settings?.userAgentString, null, null)
                return true
            }
            return false
        }
        // Tautan connect yang diklik dari Muse (mis. hubungkan GitHub):
        // tetap di dalam supaya alurnya selesai, bilah pulang menjaga.
        if (isConnectHost(host) && isMuseHost(hostOf(webView?.url))) return false
        try {
            startActivity(Intent(Intent.ACTION_VIEW, url))
            Toast.makeText(this, "Link $host dibuka di browser", Toast.LENGTH_SHORT).show()
        } catch (e: Exception) {
            Toast.makeText(this, "Browser tidak bisa membuka link itu", Toast.LENGTH_SHORT).show()
        }
        return true
    }

    /**
     * Pasang MCP lewat jalur resmi Muse: Muse tidak punya kolom
     * "tambah server MCP" di Settings; konektor kustom diminta di chat
     * dan server harus https publik (Muse berjalan di cloud). Form ini
     * hanya menyusun prompt resminya dan menempelkannya ke kotak chat
     * akun ini tanpa terkirim; Kukuh periksa lalu kirim sendiri.
     * Tidak ada token yang disimpan MuseRoom.
     */
    private fun mcpDialog() {
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
        }
        box.addView(body(
            this,
            "Server MCP harus alamat https publik. Prompt konektornya " +
                "ditempel ke kotak chat akun ini, tidak terkirim otomatis.",
            muted = true, size = 13f
        ))
        val nameInput = EditText(this).apply {
            hint = "Nama konektor, mis. GitHub"
            setTextColor(Palette.TEXT); setHintTextColor(Palette.MUTED)
        }
        val urlInput = EditText(this).apply {
            hint = "https://contoh.com/mcp"
            setTextColor(Palette.TEXT); setHintTextColor(Palette.MUTED)
        }
        val authGroup = RadioGroup(this).apply { orientation = RadioGroup.VERTICAL }
        val authOptions = listOf("OAuth", "API key lewat Secure Vault", "Tanpa auth")
        authOptions.forEachIndexed { i, label ->
            authGroup.addView(RadioButton(this).apply {
                text = label; id = i + 1
                setTextColor(Palette.TEXT)
                isChecked = i == 0
                background = android.graphics.drawable.GradientDrawable().apply {
                    cornerRadius = dp(14).toFloat()
                    setColor(Palette.SURFACE2)
                    setStroke(dp(1), 0xFF3A424D.toInt())
                }
                setPadding(dp(14), dp(12), dp(14), dp(12))
                layoutParams = LinearLayout.LayoutParams(
                    android.view.ViewGroup.LayoutParams.MATCH_PARENT,
                    android.view.ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = dp(10) }
            })
        }
        box.addView(nameInput); box.addView(urlInput); box.addView(authGroup)
        AlertDialog.Builder(this)
            .setTitle("Pasang MCP")
            .setView(box)
            .setPositiveButton("Tempel ke chat") { _, _ ->
                val name = nameInput.text.toString().trim()
                val url = urlInput.text.toString().trim()
                val auth = authOptions[(authGroup.checkedRadioButtonId - 1).coerceIn(0, 2)]
                val uri = Uri.parse(url)
                val host = uri.host.orEmpty().lowercase()
                val privateHost = host.isBlank() || host == "localhost" ||
                    host.endsWith(".local") || host == "::1" ||
                    Regex("^(127\\.|10\\.|192\\.168\\.|172\\.(1[6-9]|2\\d|3[01])\\.)").containsMatchIn(host)
                if (name.isBlank() || uri.scheme != "https" || privateHost) {
                    Toast.makeText(
                        this,
                        "Isi nama dan alamat https publik yang benar dulu",
                        Toast.LENGTH_LONG
                    ).show()
                    return@setPositiveButton
                }
                val authLine = when (auth) {
                    "OAuth" -> "Autentikasinya OAuth, arahkan saya ke halaman login resminya."
                    "API key lewat Secure Vault" ->
                        "Autentikasinya API key lewat Secure Vault, jangan minta kuncinya di chat."
                    else -> "Server ini tanpa autentikasi."
                }
                val prompt = "Tolong pasang konektor kustom (MCP) bernama \"$name\" " +
                    "dengan alamat server $url. $authLine " +
                    "Ikuti jalur konektor resmi Muse dan konfirmasi dulu sebelum " +
                    "menghubungkan apa pun."
                pasteIntoComposer(prompt)
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    /** Tempel teks ke kotak chat tanpa mengirim; gagal = tampilkan untuk disalin. */
    private fun pasteIntoComposer(text: String) {
        val wv = webView ?: return
        val quoted = JSONObject.quote(text)
        val js = """
            (function(){
              var el = document.querySelector('textarea') ||
                document.querySelector('[contenteditable="true"]');
              if (!el) return 'tidak-ada';
              el.focus();
              if (el.tagName === 'TEXTAREA') {
                var setter = Object.getOwnPropertyDescriptor(
                  window.HTMLTextAreaElement.prototype, 'value').set;
                setter.call(el, $quoted);
                el.dispatchEvent(new Event('input', {bubbles:true}));
                el.dispatchEvent(new Event('change', {bubbles:true}));
              } else {
                document.execCommand('selectAll', false, null);
                document.execCommand('insertText', false, $quoted);
              }
              return 'ok';
            })()
        """.trimIndent()
        wv.evaluateJavascript(js) { result ->
            if (result?.contains("ok") == true) {
                Toast.makeText(
                    this,
                    "Prompt MCP tertempel. Periksa dulu, lalu kirim sendiri.",
                    Toast.LENGTH_LONG
                ).show()
            } else {
                AlertDialog.Builder(this)
                    .setTitle("Kotak chat tidak ditemukan")
                    .setMessage("Salin prompt ini dan tempel sendiri:\n\n$text")
                    .setPositiveButton("Tutup", null)
                    .show()
            }
        }
    }

    /** Ganti proxy dari dalam chat: pilihan sama seperti beranda,
     *  termasuk tanpa proxy ikut VPN HP. Sesudah ganti, activity dibuat
     *  ulang supaya override proses ini sesuai jalur baru; sesi login dan
     *  URL chat terakhir tetap karena data slot tidak disentuh. */
    private fun pickRouteInChat() {
        val data = Store.load(this)
        val account = data.accounts.firstOrNull { it.id == accountId }
        accountRef = account ?: return
        fun finish() {
            Store.save(this, data)
            persistAll()
            Toast.makeText(this, "Jalur diganti, memuat ulang chat…", Toast.LENGTH_SHORT).show()
            recreate()
        }
        // Urutan label: tanpa proxy, profil VPN, lalu proxy Webshare.
        val labels = mutableListOf(
            "Jaringan HP" +
                if (account.noProxy && account.vpnId.isBlank()) " · dipakai akun ini" else ""
        )
        labels += data.vpns.map { v ->
            val holder = data.accounts.firstOrNull { it.vpnId == v.id && it.id != account.id }
            "VPN ${v.name} · ${v.endpoint}" + when {
                v.id == account.vpnId -> " · dipakai akun ini"
                holder != null -> " · dipakai ${holder.name}"
                else -> " · bebas"
            }
        }
        labels += data.proxies.map { p ->
            val group = data.groups.firstOrNull { it.id == p.groupId }
            val holder = data.accounts.firstOrNull { it.proxyId == p.id && it.id != account.id }
            "${group?.name ?: "-"} · ${p.label()}" +
                when {
                    p.id == account.proxyId && account.vpnId.isBlank() -> " · dipakai akun ini"
                    holder != null -> " · dipakai ${holder.name}"
                    else -> " · bebas"
                }
        }
        val options = mutableListOf(
            DialogOption(
                    "Jaringan HP",
                "Ikut jaringan/VPN HP" +
                    if (account.noProxy && account.vpnId.isBlank()) " · dipakai akun ini" else "",
                selected = account.noProxy && account.vpnId.isBlank()
            )
        )
        options += data.vpns.map { v ->
            val holder = data.accounts.firstOrNull { it.vpnId == v.id && it.id != account.id }
            DialogOption(
                "VPN ${v.name}",
                v.endpoint + when {
                    v.id == account.vpnId -> " · dipakai akun ini"
                    holder != null -> " · dipakai ${holder.name}"
                    else -> " · bebas"
                },
                selected = v.id == account.vpnId
            )
        }
        options += data.proxies.map { p ->
            val group = data.groups.firstOrNull { it.id == p.groupId }
            val holder = data.accounts.firstOrNull { it.proxyId == p.id && it.id != account.id }
            DialogOption(
                "${group?.name ?: "-"} · ${p.label()}",
                "Proxy Webshare" + when {
                    p.id == account.proxyId && account.vpnId.isBlank() -> " · dipakai akun ini"
                    holder != null -> " · dipakai ${holder.name}"
                    else -> " · bebas"
                },
                selected = p.id == account.proxyId && account.vpnId.isBlank()
            )
        }
        optionDialog(this, "Jalur jaringan untuk ${account.name}", options) { which ->
                when {
                    which == 0 -> {
                        if (account.noProxy && account.vpnId.isBlank()) return@optionDialog
                        account.proxyId = ""
                        account.vpnId = ""
                        account.noProxy = true
                        finish()
                    }
                    which <= data.vpns.size -> {
                        val chosen = data.vpns[which - 1]
                        if (chosen.id == account.vpnId) return@optionDialog
                        account.vpnId = chosen.id
                        account.proxyId = ""
                        account.noProxy = false
                        finish()
                    }
                    else -> {
                        val chosen = data.proxies[which - 1 - data.vpns.size]
                        if (chosen.id == account.proxyId && account.vpnId.isBlank()) return@optionDialog
                        val holder = data.accounts.firstOrNull {
                            it.proxyId == chosen.id && it.id != account.id
                        }
                        if (holder == null) {
                            account.proxyId = chosen.id
                            account.vpnId = ""
                            account.noProxy = false
                            finish()
                        } else {
                            AlertDialog.Builder(this)
                                .setTitle("Proxy dipakai ${holder.name}")
                                .setMessage(
                                    "Pakai bersama, atau timpa supaya ${holder.name} " +
                                        "kehilangan proxy ini?"
                                )
                                .setPositiveButton("Pakai bersama") { _, _ ->
                                    account.proxyId = chosen.id
                                    account.vpnId = ""
                                    account.noProxy = false
                                    finish()
                                }
                                .setNegativeButton("Timpa") { _, _ ->
                                    holder.proxyId = ""
                                    holder.noProxy = false
                                    account.proxyId = chosen.id
                                    account.vpnId = ""
                                    account.noProxy = false
                                    finish()
                                }
                                .setNeutralButton("Batal", null)
                                .show()
                        }
                    }
                }
        }
    }

    private fun goHome() {
        persistAll()
        // Pilihan manual Kukuh: ikon launcher sesudah ini ke dashboard,
        // bukan meneruskan ke chat ini lagi.
        Store.writeLastRoom(this, "dashboard")
        startActivity(Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        })
        finish()
    }

    private fun applyProxyOverride(localPort: Int, done: () -> Unit) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            // Jangan panggil done(): itu memuat halaman tanpa jalur akun.
            runOnUiThread {
                routeReady = false
                webView?.stopLoading()
                webView?.visibility = View.INVISIBLE
                showError(
                    "WebView HP ini tidak mendukung proxy per akun, jadi halaman " +
                        "tidak dimuat supaya tidak bocor keluar jalur. Ganti jalur " +
                        "ke tanpa proxy bila memang ingin lewat jaringan HP."
                )
            }
            return
        }
        val config = ProxyConfig.Builder()
            .addProxyRule("127.0.0.1:$localPort")
            .addDirect()
            .build()
        ProxyController.getInstance().setProxyOverride(
            config,
            { it.run() },
            { done() }
        )
    }

    /** Lepas proxy override proses ini; jaringan kembali ikut HP/VPN. */
    private fun clearProxyOverride(done: () -> Unit) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            done()
            return
        }
        ProxyController.getInstance().clearProxyOverride({ it.run() }, { done() })
    }

    /** Bukti IP + negara keluar lewat jalur akun ini, disimpan untuk
     *  beranda dan zona/bahasa otomatis mengikuti negara jalur. */
    private fun checkExitIp(localPort: Int, line: android.widget.TextView) {
        io.execute {
            var text = "IP gagal diperiksa"
            try {
                val proxy = if (localPort > 0) {
                    Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", localPort))
                } else Proxy.NO_PROXY
                var ip = ""; var country = ""
                try {
                    val conn = URL("https://ipapi.co/json/").openConnection(proxy) as HttpURLConnection
                    conn.connectTimeout = 15_000; conn.readTimeout = 15_000
                    conn.setRequestProperty("User-Agent", "MuseRoom")
                    val body = conn.inputStream.bufferedReader().readText()
                    conn.disconnect()
                    val o = JSONObject(body)
                    ip = o.optString("ip"); country = o.optString("country_code")
                } catch (e: Exception) { }
                if (ip.isBlank()) {
                    val conn = URL("https://api.ipify.org").openConnection(proxy) as HttpURLConnection
                    conn.connectTimeout = 15_000; conn.readTimeout = 15_000
                    ip = conn.inputStream.bufferedReader().readText().trim()
                    conn.disconnect()
                }
                val countryChanged = country.isNotBlank() && country != state.exitCountry
                state = state.copy(
                    exitIp = ip,
                    exitCountry = if (country.isNotBlank()) country else state.exitCountry
                )
                persistState()
                text = "IP $ip · " + LocaleProfile.shortLabel(accountRef, state.exitCountry)
                if (countryChanged) {
                    // Negara jalur baru terdeteksi: pasang zona/bahasa
                    // otomatisnya ke halaman yang sedang terbuka.
                    runOnUiThread { webView?.let { injectLocale(it) } }
                }
            } catch (e: Exception) { }
            runOnUiThread { line.text = text }
        }
    }

    /** Sinyal zona waktu + bahasa halaman mengikuti preset efektif akun.
     *  Geolokasi tidak disentuh (tetap mati). */
    private fun injectLocale(wv: WebView) {
        // Sinyal zona/bahasa hanya untuk Muse/auth, tidak bocor ke asing.
        val host = hostOf(wv.url)
        if (host.isNotBlank() && !isMuseOrAuthHost(host)) return
        val preset = LocaleProfile.effective(accountRef, state.exitCountry) ?: return
        val tz = JSONObject.quote(preset.timeZone)
        val lang = JSONObject.quote(preset.language)
        val js = """
        (function(){
          try {
            Object.defineProperty(navigator, 'language', {get: function(){ return $lang; }});
            Object.defineProperty(navigator, 'languages', {get: function(){ return [$lang, $lang.split('-')[0]]; }});
          } catch(e) {}
          try {
            if (!window.__mrIntl) {
              window.__mrIntl = Intl.DateTimeFormat;
              var Orig = window.__mrIntl;
              Intl.DateTimeFormat = function(locales, options) {
                options = options || {};
                if (!options.timeZone && window.__mrTz) options.timeZone = window.__mrTz;
                return new Orig(locales || window.__mrLang, options);
              };
              Intl.DateTimeFormat.prototype = Orig.prototype;
              Intl.DateTimeFormat.supportedLocalesOf = Orig.supportedLocalesOf;
            }
            window.__mrTz = $tz;
            window.__mrLang = $lang;
          } catch(e) {}
        })()
        """.trimIndent()
        try { wv.evaluateJavascript(js, null) } catch (e: Exception) { }
    }

    /** Atur zona waktu & bahasa akun ini dari dalam chat. */
    private fun localeDialogInChat() {
        val data = Store.load(this)
        val account = data.accounts.firstOrNull { it.id == accountId } ?: return
        showLocaleDialog(account) { mode, preset ->
            account.localeMode = mode
            account.localePreset = preset
            Store.save(this, data)
            accountRef = account
            Toast.makeText(this, "Zona waktu & bahasa diganti, memuat ulang chat…", Toast.LENGTH_SHORT).show()
            persistAll()
            recreate()
        }
    }

    fun showLocaleDialog(account: Account, onSave: (String, String) -> Unit) {
        val autoLabel = LocaleProfile.byCode(state.exitCountry)?.let {
            "Otomatis ikut negara jalur · sekarang ${it.label}"
        } ?: "Otomatis ikut negara jalur"
        val opts = mutableListOf(
            DialogOption(autoLabel, "zona & bahasa mengikuti IP akun ini",
                selected = account.localeMode == "auto"),
            DialogOption("Ikut HP", "zona & bahasa HP apa adanya",
                selected = account.localeMode == "hp"),
        )
        LocaleProfile.presets.forEach { p ->
            opts += DialogOption("Manual · ${p.label}", "",
                selected = account.localeMode == "manual" && account.localePreset == p.code)
        }
        optionDialog(this, "Zona waktu & bahasa ${account.name}", opts) { which ->
            when (which) {
                0 -> onSave("auto", account.localePreset)
                1 -> onSave("hp", account.localePreset)
                else -> onSave("manual", LocaleProfile.presets[which - 2].code)
            }
        }
    }

    private fun today(): String =
        SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())

    private fun persistUsage() {
        if (accountId.isNotBlank()) {
            Store.writeUsage(this, accountId, localCycle, localToday, localDay)
        }
    }

    private fun persistState() {
        if (accountId.isNotBlank()) Store.writeState(this, accountId, state)
    }

    private fun persistAll() {
        webView?.url?.let { rememberUrl(it) }
        persistUsage()
        persistState()
        CookieManager.getInstance().flush()
    }

    private fun sleepNow() {
        captureFrameAndAvatar()
        state = state.copy(awake = false, forwarderPort = 0)
        persistAll()
        finish()
        Process.killProcess(Process.myPid())
    }

    override fun onResume() {
        super.onResume()
        foreground = true
        if (accountId.isNotBlank()) Store.writeLastRoom(this, accountId)
        try {
            setTaskDescription(
                android.app.ActivityManager.TaskDescription(
                    accountName.ifBlank { "MuseRoom" }
                )
            )
        } catch (e: Exception) { }
        state = state.copy(awake = true, lastOpenedUnix = System.currentTimeMillis() / 1000)
        persistState()
        webView?.onResume()
        // Penjaga latar proses slot ini (switch Jalan di latar).
        BackgroundService.ensure(this, slot)
    }

    override fun onPause() {
        foreground = false
        captureFrameAndAvatar()
        persistAll()
        // WebView tidak di-pause penuh: pemantau persetujuan harus tetap
        // hidup saat akun bangun di latar supaya notif bisa muncul.
        super.onPause()
    }

    override fun onDestroy() {
        if (Approvals.liveInstances[slot] === this) Approvals.liveInstances.remove(slot)
        approvalHandler.removeCallbacksAndMessages(null)
        state = state.copy(awake = false)
        persistAll()
        try { unregisterReceiver(sleepReceiver) } catch (e: Exception) { }
        forwarder?.stop()
        vpnTunnel?.stop()
        webView?.destroy()
        super.onDestroy()
    }

    /**
     * Tidur kondisional mengikuti HP: tanpa batas angka tetap. Bila Android
     * menekan memori kritis dan akun ini tidak sedang dilihat, proses ini
     * menidurkan dirinya. Sesi, URL terakhir, dan pemakaian lokal sudah
     * tersimpan; membuka akun lagi membangunkannya tanpa login ulang.
     */
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        // Akun terakhir yang dilihat tidak ditidurkan paksa: kembali dari
        // Home harus persis seperti ditinggal. Akun latar lain tetap tidur.
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL && !foreground &&
            accountId !in Store.recentAccountIds(this, Store.load(this)) &&
            !(Store.backgroundOn(this) &&
                (state.liveKind == "working" || state.liveKind == "approval"))
        ) {
            sleepNow()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (customView != null) {
            webView?.webChromeClient?.onHideCustomView()
            return
        }
        val wv = webView
        if (wv != null && isForeignUrl(wv.url)) {
            // Di halaman asing Back pulang ke Muse, bukan berputar di
            // riwayat situs asing. Halaman auth login tetap normal.
            returnToMuse()
        } else if (wv != null && wv.canGoBack()) wv.goBack() else goHome()
    }


    /**
     * Pemantau kartu persetujuan Muse di halaman akun yang bangun.
     * Deteksi DOM: tombol Izinkan/Selalu izinkan/Tolak yang terlihat,
     * detail dari teks kartu di sekitarnya. Kartu baru -> notif
     * expandable berisi detail + aksi langsung. Jenis yang sudah
     * "Selalu izinkan" ditekan otomatis dan dicatat.
     */
    /**
     * Cermin avatar hidup + status Muse sebenarnya, dipanggil berkala
     * selama akun bangun: frame maskot dan teks statusnya ditulis ke
     * cache avatar + state akun, dashboard menampilkannya. Idle pose-nya
     * sama seperti di dalam; sedang bekerja frame berganti mengikuti
     * animasi di dalam. Avatar pilihan manual tidak ditimpa frame.
     */
    private fun pollLive() {
        val wv = webView ?: return
        if (!routeReady) return
        if (!isMuseHost(hostOf(wv.url))) return
        liveTick++
        // Status dari pill di tengah atas saja; avatar dicrop langsung
        // dari tampilan WebView (maskot di tengah atas chat), berhenti
        // menebak elemen DOM yang selama ini gagal diam-diam.
        wv.evaluateJavascript(Avatar.LIVE_JS) { raw ->
            try {
                val text = org.json.JSONTokener(raw ?: "\"\"").nextValue().toString()
                if (text.isNotBlank()) {
                    val o = org.json.JSONObject(text)
                    val kind = o.optString("kind")
                    val status = o.optString("status")
                    val img = o.optString("img")
                    if (img.isNotBlank()) {
                        val manual = getSharedPreferences("ui", MODE_PRIVATE)
                            .getBoolean("avatar-manual-$accountId", false)
                        if (!manual) io.execute { Avatar.saveDataUrl(this, accountId, img) }
                    }
                    if (state.liveKind != "approval" &&
                        (state.liveKind != kind || state.liveStatus != status)
                    ) {
                        state = state.copy(liveKind = kind, liveStatus = status)
                        persistState()
                    }
                    val reply = o.optString("reply")
                    if (reply.isNotBlank()) {
                        lastReplyText = reply
                        trackUnreadReply(reply, kind)
                    }
                    trackDoneTransition(kind)
                }
            } catch (e: Exception) {
                // Halaman berubah struktur: dashboard pakai frame terakhir.
            }
        }
        if (foreground) captureFrameAndAvatar()
    }

    /**
     * Notifikasi selesai kerja: hanya transisi nyata Sedang bekerja ->
     * Siap/Bangun. Syarat presisi anti-palsu dan anti-spam:
     * - "working" teramati >= 2 pemantauan berturut-turut dulu;
     * - sesudahnya status kosong (idle) >= 2 pemantauan berturut-turut;
     * - halaman masih Muse (pindah halaman bukan selesai);
     * - tidak sedang menunggu persetujuan (itu bukan selesai);
     * - chat akun ini tidak sedang dibuka di depan (pengguna melihat);
     * - switch Notifikasi selesai di Pengaturan menyala;
     * - jeda minimal 60 detik antar notif selesai akun ini.
     * Akun tidur tidak memantau, jadi tidak ada notif dari akun tidur.
     */
    private fun trackDoneTransition(kind: String) {
        val url = webView?.url.orEmpty()
        if (!url.contains("muse.ai") && !url.contains("meta.ai")) {
            idleStreak = 0
            return
        }
        if (state.liveKind == "approval") {
            idleStreak = 0
            return
        }
        if (kind == "working") {
            workingStreak++
            idleStreak = 0
            if (workingStreak >= 2) wasWorking = true
            return
        }
        // kind kosong = pill status kerja tidak ada = idle/siap.
        workingStreak = 0
        if (!wasWorking) {
            idleStreak = 0
            return
        }
        idleStreak++
        if (idleStreak < 2) return
        wasWorking = false
        idleStreak = 0
        val now = System.currentTimeMillis()
        if (foreground) return
        if (!Store.doneNotifOn(this)) return
        if (now - lastDoneNotifAt < 60_000) return
        lastDoneNotifAt = now
        Approvals.notifyDone(this, slot, accountId, accountName, lastReplyText)
    }

    /**
     * Balasan belum terbaca: cuplikan balasan terakhir berubah selagi
     * chat tidak dibuka di depan dan Muse tidak sedang bekerja.
     * Ringkasan tertutup, detail saat notif diperluas (hide and seek),
     * jeda 60 detik, switch Notifikasi selesai yang sama.
     */
    private fun trackUnreadReply(reply: String, kind: String) {
        val hash = Store.sha256Hex(reply)
        if (foreground || kind == "working" || state.liveKind == "approval") {
            lastReplyHash = hash
            return
        }
        if (lastReplyHash.isBlank()) { lastReplyHash = hash; return }
        if (hash == lastReplyHash) return
        lastReplyHash = hash
        if (!Store.doneNotifOn(this)) return
        val now = System.currentTimeMillis()
        if (now - lastReplyNotifAt < 60_000) return
        lastReplyNotifAt = now
        Approvals.notifyReply(this, slot, accountId, accountName, reply)
    }

    /**
     * Crop maskot dari tampilan WebView sendiri + simpan frame terakhir
     * chat sebagai placeholder pindah akun. Hanya saat halaman Muse
     * tampil di depan supaya crop-nya benar-benar maskot akun ini.
     */
    private fun captureFrameAndAvatar() {
        val wv = webView ?: return
        if (!routeReady || wv.width <= 0 || wv.height <= 0) return
        val url = wv.url.orEmpty()
        if (!url.contains("muse.ai") && !url.contains("meta.ai")) return
        try {
            val scale = 0.5f
            val bmp = android.graphics.Bitmap.createBitmap(
                (wv.width * scale).toInt(), (wv.height * scale).toInt(),
                android.graphics.Bitmap.Config.ARGB_8888
            )
            val canvas = android.graphics.Canvas(bmp)
            canvas.scale(scale, scale)
            wv.draw(canvas)
            // Maskot Muse: tengah horizontal, dekat atas area chat.
            val side = minOf((bmp.width * 0.20f).toInt(), (bmp.height * 0.11f).toInt())
                .coerceAtLeast(48)
            val cx = bmp.width / 2
            val cy = (bmp.height * 0.078f).toInt()
            val left = (cx - side / 2).coerceIn(0, bmp.width - side)
            val top = (cy - side / 2).coerceIn(0, bmp.height - side)
            val crop = android.graphics.Bitmap.createBitmap(bmp, left, top, side, side)
            // Tolak crop kosong/seragam (halaman belum menggambar maskot).
            var varied = false
            val first = crop.getPixel(side / 2, side / 2)
            outer@ for (yy in 0 until side step 8) {
                for (xx in 0 until side step 8) {
                    if (kotlin.math.abs(crop.getPixel(xx, yy) - first) > 0x101010) {
                        varied = true; break@outer
                    }
                }
            }
            val saveFrame = ++frameTick % 8 == 1
            io.execute {
                // Avatar dari elemen video halaman (cara desktop), bukan crop.
                if (saveFrame) {
                    try {
                        val small = android.graphics.Bitmap.createScaledBitmap(
                            bmp, 360, (360f * bmp.height / bmp.width).toInt(), true
                        )
                        java.io.FileOutputStream(Store.frameFile(this, accountId)).use { out ->
                            small.compress(android.graphics.Bitmap.CompressFormat.JPEG, 70, out)
                        }
                    } catch (e: Exception) { }
                }
            }
        } catch (e: Exception) {
            // Crop gagal: dashboard pakai avatar/frame terakhir.
        }
    }

    private fun startApprovalWatcher() {
        if (approvalWatcherStarted) return
        approvalWatcherStarted = true
        val tick = object : Runnable {
            override fun run() {
                pollApprovals()
                pollLive()
                approvalHandler.postDelayed(this, 4000)
            }
        }
        approvalHandler.postDelayed(tick, 1500)
    }

    private fun pollApprovals() {
        val wv = webView ?: return
        if (!routeReady) return
        // Tombol Izinkan/Tolak situs asing bukan kartu persetujuan Muse.
        if (!isMuseHost(hostOf(wv.url))) return
        val js = """
            (function(){
              var labels = /^(izinkan|selalu izinkan|allow|always allow|setuju|approve|tolak|deny|reject)$/i;
              var btns = Array.prototype.slice.call(document.querySelectorAll('button,[role="button"]'));
              var hits = btns.filter(function(b){
                var t = (b.innerText || b.textContent || '').trim();
                var r = b.getBoundingClientRect();
                return labels.test(t) && r.width > 0 && r.height > 0;
              });
              if (!hits.length) return JSON.stringify([]);
              var cards = [];
              hits.forEach(function(b){
                var el = b;
                for (var i = 0; i < 8 && el.parentElement; i++) {
                  el = el.parentElement;
                  var txt = (el.innerText || '').trim();
                  if (txt.length > 40 && txt.length < 4000) break;
                }
                var detail = (el.innerText || '').trim().replace(/\n{3,}/g, '\n\n');
                var id = 'mr' + Math.abs(detail.split('').reduce(function(a,c){return ((a<<5)-a+c.charCodeAt(0))|0;},0));
                el.setAttribute('data-museroom-approval', id);
                if (!cards.some(function(c){ return c.id === id; })) {
                  cards.push({id: id, detail: detail.slice(0, 3000)});
                }
              });
              return JSON.stringify(cards);
            })()
        """.trimIndent()
        wv.evaluateJavascript(js) { result ->
            try {
                val raw = org.json.JSONArray(
                    org.json.JSONTokener(result ?: "[]").nextValue().toString()
                )
                if (raw.length() == 0 && state.liveKind == "approval") {
                    state = state.copy(liveKind = "", liveStatus = "")
                    persistState()
                }
                for (i in 0 until raw.length()) {
                    val card = raw.getJSONObject(i)
                    val id = card.optString("id")
                    val detail = card.optString("detail")
                    if (id.isBlank() || detail.isBlank()) continue
                    val title = detail.lineSequence().firstOrNull { it.isNotBlank() }
                        ?.take(80) ?: "Persetujuan"
                    val kind = title.lowercase()
                        .replace(Regex("[^a-z0-9 ]"), "").trim().take(60)
                        .ifBlank { "persetujuan" }
                    if (pendingDecision.isNotBlank() &&
                        (pendingApprovalId.isBlank() || pendingApprovalId == id)
                    ) {
                        val decision = pendingDecision
                        pendingDecision = ""
                        pendingApprovalId = ""
                        seenApprovals.add(id)
                        applyApprovalDecision(id, decision) { }
                        continue
                    }
                    if (id in seenApprovals) continue
                    seenApprovals.add(id)
                    if (Approvals.alwaysAllowed(this, accountId, kind)) {
                        Approvals.logDecision(
                            this, accountName,
                            "Diizinkan otomatis (selalu izinkan)", kind, detail
                        )
                        applyApprovalDecision(id, Approvals.DECIDE_ALLOW) { }
                    } else {
                        state = state.copy(
                            liveKind = "approval", liveStatus = "Butuh persetujuan"
                        )
                        persistState()
                        Approvals.notifyApproval(
                            this, slot, accountId, accountName, id, kind, title, detail
                        )
                    }
                }
            } catch (e: Exception) {
                // Halaman berubah struktur: deteksi diam, kartu tetap di chat.
            }
        }
    }

    /** Tekan tombol persetujuan di halaman sesuai keputusan dari notif. */
    fun applyApprovalDecision(approvalId: String, decision: String, done: (Boolean) -> Unit) {
        val wv = webView
        if (wv == null || !routeReady || !isMuseHost(hostOf(wv.url))) {
            done(false); return
        }
        val wanted = when (decision) {
            Approvals.DECIDE_ALWAYS -> listOf("selalu izinkan", "always allow", "izinkan", "allow")
            Approvals.DECIDE_ALLOW -> listOf("izinkan", "allow", "setuju", "approve")
            else -> listOf("tolak", "deny", "reject")
        }
        val wantedJson = org.json.JSONArray(wanted).toString()
        val js = """
            (function(){
              var wanted = $wantedJson;
              var card = document.querySelector('[data-museroom-approval="$approvalId"]') || document;
              var btns = Array.prototype.slice.call(card.querySelectorAll('button,[role="button"]'));
              for (var w = 0; w < wanted.length; w++) {
                for (var i = 0; i < btns.length; i++) {
                  var t = (btns[i].innerText || btns[i].textContent || '').trim().toLowerCase();
                  if (t === wanted[w]) { btns[i].click(); return 'ok:' + t; }
                }
              }
              return 'tidak-ada';
            })()
        """.trimIndent()
        runOnUiThread {
            wv.evaluateJavascript(js) { result ->
                val ok = result?.contains("ok:") == true
                if (ok) seenApprovals.remove(approvalId)
                done(ok)
            }
        }
    }

    companion object {
        const val EXTRA_ACCOUNT_ID = "accountId"
        const val EXTRA_ACCOUNT_NAME = "accountName"
        const val ACTION_SLEEP = "id.museroom.app.SLEEP_ACCOUNT"
        const val ACTION_CLEAR_SESSION = "id.museroom.app.CLEAR_SESSION"
        const val ACTION_SPEED_TEST = "id.museroom.app.SPEED_TEST"
        const val REQ_FILE_CHOOSER = 7101
        const val REQ_MEDIA_PERMISSION = 7102
    }

    /** Unduhan lampiran chat (termasuk APK besar): streaming native
     *  lewat forwarder jalur akun ini (proxy/VPN tetap dipakai, tidak
     *  bocor ke jaringan HP), cookie sesi akun ini per hop redirect,
     *  ditulis bertahap ke Downloads. Jalur lama fetch-blob+base64 di
     *  halaman gagal untuk lampiran muse.ai/files/... karena
     *  redirect ke storage bertanda tangan kena CORS dan berkas besar
     *  meledak di memori/bridge. blob:/data: (ekspor Markdown/PDF)
     *  tetap diambil dari konteks halaman, kini chunked. */
    /** Link yang menunjuk file lampiran Muse, bukan halaman chat:
     *  path files/download/attachment atau berakhiran ekstensi file. */
    private fun isFileLink(url: Uri): Boolean {
        val path = (url.path ?: "").lowercase()
        if (path.contains("/files/") || path.contains("/file/") ||
            path.contains("/download") || path.contains("/attachment")) {
            return true
        }
        val last = path.substringAfterLast('/')
        val ext = last.substringAfterLast('.', "")
        return ext in setOf(
            "apk", "zip", "pdf", "md", "txt", "csv", "json", "png", "jpg",
            "jpeg", "gif", "webp", "mp4", "mp3", "wav", "doc", "docx",
            "xls", "xlsx", "ppt", "pptx", "html", "htm"
        )
    }

    private fun handleDownload(url: String, ua: String?, cd: String?, mime: String?) {
        // Unduhan hanya dari halaman Muse/auth ruangan ini.
        if (!isMuseOrAuthHost(hostOf(webView?.url))) {
            Toast.makeText(this, "Unduhan dari halaman luar ditolak",
                Toast.LENGTH_LONG).show()
            return
        }
        try {
            if (url.startsWith("blob:") || url.startsWith("data:")) {
                val name = URLUtil.guessFileName(url, cd, mime)
                webView?.evaluateJavascript(blobFetchJs(url, name, mime ?: ""), null)
                Toast.makeText(this, "Mengunduh $name\u2026", Toast.LENGTH_SHORT).show()
                return
            }
            val name = URLUtil.guessFileName(url, cd, mime)
            streamDownload(url, name, ua, mime)
        } catch (e: Exception) {
            Toast.makeText(this, "Unduhan gagal dimulai: ${e.message}",
                Toast.LENGTH_LONG).show()
        }
    }

    /** Streaming http/https ke Downloads dengan progres notifikasi.
     *  Redirect diikuti manual supaya cookie hanya dikirim ke host
     *  yang berhak dan nama/MIME akhir dari Content-Disposition. */
    private fun streamDownload(startUrl: String, hintName: String,
                               ua: String?, hintMime: String?) {
        val port = localPort
        val agent = ua ?: webView?.settings?.userAgentString ?: ""
        Toast.makeText(this, "Mengunduh $hintName\u2026", Toast.LENGTH_SHORT).show()
        Thread {
            val notifId = (System.currentTimeMillis() % 100000).toInt() + 7
            var pendingUri: Uri? = null
            var legacyFile: File? = null
            try {
                var url = startUrl
                var conn: HttpURLConnection? = null
                var hops = 0
                while (true) {
                    val proxy = if (port > 0) Proxy(
                        Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", port))
                        else Proxy.NO_PROXY
                    conn = (URL(url).openConnection(proxy) as HttpURLConnection).apply {
                        instanceFollowRedirects = false
                        connectTimeout = 30000
                        readTimeout = 60000
                        setRequestProperty("User-Agent", agent)
                        setRequestProperty("Accept", "*/*")
                        // Identity: panjang isi harus sama byte yang
                        // ditulis, gzip transparan mengacaukan cek utuh.
                        setRequestProperty("Accept-Encoding", "identity")
                        setRequestProperty("Referer", "https://muse.ai/")
                        CookieManager.getInstance().getCookie(url)?.let {
                            setRequestProperty("Cookie", it)
                        }
                    }
                    val code = conn.responseCode
                    if (code in intArrayOf(301, 302, 303, 307, 308)) {
                        val loc = conn.getHeaderField("Location")
                            ?: throw IllegalStateException("redirect tanpa alamat (HTTP $code)")
                        conn.disconnect()
                        if (++hops > 10) throw IllegalStateException("redirect terlalu banyak")
                        url = URL(URL(url), loc).toString()
                        continue
                    }
                    if (code !in 200..299) {
                        val body = try {
                            conn.errorStream?.bufferedReader()?.readText()?.take(160).orEmpty()
                        } catch (e: Exception) { "" }
                        throw IllegalStateException("HTTP $code $body".trim())
                    }
                    break
                }
                val c = conn!!
                val cdName = filenameFromDisposition(
                    c.getHeaderField("Content-Disposition"))
                var name = (cdName ?: hintName)
                    .replace(Regex("[\\\\/:*?\"<>|]"), "_")
                    .ifBlank { "unduhan-museroom" }
                var mime = c.contentType?.substringBefore(';')?.trim()
                    ?.ifBlank { null } ?: hintMime?.ifBlank { null }
                    ?: "application/octet-stream"
                if (!name.contains('.')) {
                    val ext = android.webkit.MimeTypeMap.getSingleton()
                        .getExtensionFromMimeType(mime)
                    if (!ext.isNullOrBlank()) name = "$name.$ext"
                }
                if (name.endsWith(".apk", true)) {
                    mime = "application/vnd.android.package-archive"
                }
                val total = c.contentLengthLong
                val out: java.io.OutputStream
                if (Build.VERSION.SDK_INT >= 29) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, name)
                        put(MediaStore.Downloads.MIME_TYPE, mime)
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    pendingUri = contentResolver.insert(
                        MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                        ?: throw IllegalStateException("folder Downloads tidak bisa ditulis")
                    out = contentResolver.openOutputStream(pendingUri!!)
                        ?: throw IllegalStateException("folder Downloads tidak bisa ditulis")
                } else {
                    val dir = Environment.getExternalStoragePublicDirectory(
                        Environment.DIRECTORY_DOWNLOADS)
                    dir.mkdirs()
                    legacyFile = File(dir, name)
                    out = java.io.FileOutputStream(legacyFile)
                }
                var done = 0L
                var lastNotif = 0L
                c.inputStream.use { input ->
                    out.use { output ->
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = input.read(buf)
                            if (n < 0) break
                            output.write(buf, 0, n)
                            done += n
                            val now = System.currentTimeMillis()
                            if (now - lastNotif > 1000) {
                                lastNotif = now
                                notifyDownloadProgress(notifId, name, done, total)
                            }
                        }
                    }
                }
                if (total > 0 && done < total) {
                    throw IllegalStateException(
                        "terputus di $done dari $total byte")
                }
                if (pendingUri != null) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.IS_PENDING, 0)
                    }
                    contentResolver.update(pendingUri, values, null, null)
                }
                runOnUiThread {
                    Toast.makeText(this,
                        "Tersimpan di Downloads: $name", Toast.LENGTH_LONG).show()
                    notifyDownloadDone(name)
                }
            } catch (e: Exception) {
                try { pendingUri?.let { contentResolver.delete(it, null, null) } }
                catch (_: Exception) { }
                try { legacyFile?.delete() } catch (_: Exception) { }
                val reason = e.message?.take(180) ?: e.javaClass.simpleName
                runOnUiThread {
                    // Fallback terakhir: buka link unduhan langsungnya
                    // di browser HP, supaya file tetap bisa diambil
                    // walau unduh native ditolak server/jalur.
                    var opened = false
                    try {
                        startActivity(Intent(Intent.ACTION_VIEW,
                            Uri.parse(startUrl)))
                        opened = true
                    } catch (_: Exception) { }
                    Toast.makeText(this,
                        "Gagal mengunduh $hintName: $reason" +
                            if (opened) ". Link dibuka di browser."
                            else "",
                        Toast.LENGTH_LONG).show()
                }
            } finally {
                try {
                    (getSystemService(Context.NOTIFICATION_SERVICE)
                        as NotificationManager).cancel(notifId)
                } catch (_: Exception) { }
            }
        }.start()
    }

    private fun filenameFromDisposition(cd: String?): String? {
        if (cd.isNullOrBlank()) return null
        Regex("filename\\*\\s*=\\s*(?:UTF-8'')?\"?([^\";]+)\"?",
            RegexOption.IGNORE_CASE).find(cd)?.let {
            return try {
                java.net.URLDecoder.decode(it.groupValues[1].trim(), "UTF-8")
            } catch (e: Exception) { it.groupValues[1].trim() }
        }
        Regex("filename\\s*=\\s*\"?([^\";]+)\"?",
            RegexOption.IGNORE_CASE).find(cd)?.let {
            return it.groupValues[1].trim()
        }
        return null
    }

    private fun notifyDownloadProgress(id: Int, name: String,
                                       done: Long, total: Long) {
        try {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (Build.VERSION.SDK_INT >= 26) {
                nm.createNotificationChannel(NotificationChannel(
                    "unduhan", "Unduhan MuseRoom", NotificationManager.IMPORTANCE_LOW))
            }
            val pct = if (total > 0) (done * 100 / total).toInt() else -1
            val b = android.app.Notification.Builder(this, "unduhan")
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle("Mengunduh $name")
                .setContentText(
                    if (pct >= 0) "$pct% \u00b7 ${done / 1048576} MB"
                    else "${done / 1048576} MB")
                .setOngoing(true)
            if (pct >= 0) b.setProgress(100, pct, false)
            else b.setProgress(0, 0, true)
            nm.notify(id, b.build())
        } catch (e: Exception) { }
    }

    private fun blobFetchJs(url: String, name: String, mime: String): String {
        val u = JSONObject.quote(url); val n = JSONObject.quote(name)
        val m = JSONObject.quote(mime)
        // Chunked 256KB: berkas blob besar tidak lagi jadi satu string
        // base64 raksasa yang meledak di memori/bridge.
        return """
        (function(){fetch($u).then(function(r){
          if(!r.ok) throw new Error('HTTP '+r.status);
          return r.blob();
        }).then(function(b){
          var CH=262144, off=0;
          function step(){
            var slice=b.slice(off, off+CH);
            var rd=new FileReader();
            rd.onloadend=function(){
              var s=String(rd.result); var i=s.indexOf(',');
              var last=(off+CH>=b.size);
              MuseRoomDownload.saveChunk($n, b.type||$m,
                i>=0?s.substring(i+1):'', off===0, last);
              off+=CH;
              if(!last) step();
            };
            rd.onerror=function(){MuseRoomDownload.fail('baca blob gagal');};
            rd.readAsDataURL(slice);
          }
          if(b.size===0){MuseRoomDownload.saveChunk($n,b.type||$m,'',true,true);}
          else step();
        }).catch(function(e){MuseRoomDownload.fail(String(e));});})()
        """.trimIndent()
    }

    inner class DownloadBridge {
        /** Klik lampiran http/https dari halaman: streaming native,
         *  bukan fetch-blob di halaman (CORS redirect + memori). */
        @JavascriptInterface
        fun http(url: String, name: String) {
            if (!isMuseOrAuthHost(hostOf(webView?.url))) return
            runOnUiThread {
                handleDownload(url, webView?.settings?.userAgentString,
                    if (name.isNotBlank()) "attachment; filename=\"$name\"" else null,
                    null)
            }
        }

        private var chunkUri: Uri? = null
        private var chunkFile: File? = null
        private var chunkName: String = ""

        @JavascriptInterface
        fun saveChunk(name: String, mime: String, base64: String,
                      first: Boolean, last: Boolean) {
            if (!isMuseOrAuthHost(hostOf(webView?.url))) return
            io.execute {
                try {
                    val bytes = if (base64.isEmpty()) ByteArray(0)
                        else android.util.Base64.decode(
                            base64, android.util.Base64.DEFAULT)
                    val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                        .ifBlank { "unduhan-museroom" }
                    if (first) {
                        chunkName = safe
                        if (Build.VERSION.SDK_INT >= 29) {
                            val values = ContentValues().apply {
                                put(MediaStore.Downloads.DISPLAY_NAME, safe)
                                put(MediaStore.Downloads.MIME_TYPE,
                                    mime.ifBlank { "application/octet-stream" })
                                put(MediaStore.Downloads.IS_PENDING, 1)
                            }
                            chunkUri = contentResolver.insert(
                                MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                                ?: throw IllegalStateException("insert gagal")
                            chunkFile = null
                        } else {
                            val dir = Environment
                                .getExternalStoragePublicDirectory(
                                    Environment.DIRECTORY_DOWNLOADS)
                            dir.mkdirs()
                            chunkFile = File(dir, safe)
                            chunkUri = null
                        }
                    }
                    if (bytes.isNotEmpty()) {
                        val out = if (chunkUri != null)
                            contentResolver.openOutputStream(chunkUri!!, "wa")
                            else java.io.FileOutputStream(chunkFile, !first)
                        out?.use { it.write(bytes) }
                            ?: throw IllegalStateException("tulis gagal")
                    }
                    if (last) {
                        chunkUri?.let { uri ->
                            val values = ContentValues().apply {
                                put(MediaStore.Downloads.IS_PENDING, 0)
                            }
                            contentResolver.update(uri, values, null, null)
                        }
                        val doneName = chunkName
                        chunkUri = null; chunkFile = null
                        runOnUiThread {
                            Toast.makeText(this@AccountActivity,
                                "Tersimpan di Downloads: $doneName",
                                Toast.LENGTH_LONG).show()
                            notifyDownloadDone(doneName)
                        }
                    }
                } catch (e: Exception) {
                    try { chunkUri?.let { contentResolver.delete(it, null, null) } }
                    catch (_: Exception) { }
                    chunkUri = null; chunkFile = null
                    runOnUiThread {
                        Toast.makeText(this@AccountActivity,
                            "Unduhan gagal disimpan: ${e.message}",
                            Toast.LENGTH_LONG).show()
                    }
                }
            }
        }

        @JavascriptInterface
        fun save(name: String, mime: String, base64: String) {
            // Bridge hanya melayani halaman Muse/auth, bukan situs asing.
            if (!isMuseOrAuthHost(hostOf(webView?.url))) return
            io.execute {
                try {
                    val bytes = android.util.Base64.decode(base64, android.util.Base64.DEFAULT)
                    val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                        .ifBlank { "unduhan-museroom" }
                    if (Build.VERSION.SDK_INT >= 29) {
                        val values = ContentValues().apply {
                            put(MediaStore.Downloads.DISPLAY_NAME, safe)
                            put(MediaStore.Downloads.MIME_TYPE,
                                mime.ifBlank { "application/octet-stream" })
                            put(MediaStore.Downloads.IS_PENDING, 1)
                        }
                        val uri = contentResolver.insert(
                            MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                            ?: throw IllegalStateException("insert gagal")
                        contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                        values.clear(); values.put(MediaStore.Downloads.IS_PENDING, 0)
                        contentResolver.update(uri, values, null, null)
                    } else {
                        val dir = Environment.getExternalStoragePublicDirectory(
                            Environment.DIRECTORY_DOWNLOADS)
                        dir.mkdirs()
                        java.io.File(dir, safe).writeBytes(bytes)
                    }
                    runOnUiThread {
                        Toast.makeText(this@AccountActivity,
                            "Tersimpan di Downloads: $safe", Toast.LENGTH_LONG).show()
                        notifyDownloadDone(safe)
                    }
                } catch (e: Exception) {
                    runOnUiThread {
                        Toast.makeText(this@AccountActivity,
                            "Unduhan gagal disimpan", Toast.LENGTH_LONG).show()
                    }
                }
            }
        }

        @JavascriptInterface
        fun fail(msg: String) {
            if (!isMuseOrAuthHost(hostOf(webView?.url))) return
            runOnUiThread {
                Toast.makeText(this@AccountActivity,
                    "Unduhan gagal diambil dari halaman: ${msg.take(160)}",
                    Toast.LENGTH_LONG).show()
            }
        }
    }

    /** Intent kamera untuk lampiran foto; berkas tujuan di cache
     *  khusus (file_paths kamera/) lewat FileProvider. */
    private fun cameraIntent(): Intent? {
        return try {
            val dir = File(cacheDir, "kamera").apply { mkdirs() }
            val file = File(dir, "foto-${System.currentTimeMillis()}.jpg")
            val uri = FileProvider.getUriForFile(
                this, "$packageName.fileprovider", file
            )
            val intent = Intent(MediaStore.ACTION_IMAGE_CAPTURE).apply {
                putExtra(MediaStore.EXTRA_OUTPUT, uri)
                addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            if (intent.resolveActivity(packageManager) == null) {
                null
            } else {
                cameraPhotoFile = file
                cameraPhotoUri = uri
                intent
            }
        } catch (e: Exception) {
            null
        }
    }

    private fun cancelFileChooser() {
        val cb = filePathCallback
        filePathCallback = null
        cb?.onReceiveValue(null)
    }

    /** Jalankan pilihan menu + : Kamera/Foto/Video/File. */
    private fun launchAttachment(choice: String, multi: Boolean, accepts: List<String>) {
        try {
            when (choice) {
                "Kamera" -> {
                    val intent = cameraIntent()
                    if (intent == null) {
                        Toast.makeText(this, "Kamera tidak tersedia", Toast.LENGTH_LONG).show()
                        cancelFileChooser(); return
                    }
                    @Suppress("DEPRECATION")
                    startActivityForResult(intent, REQ_FILE_CHOOSER)
                }
                "Foto" -> pickFiles("image/*", multi)
                "Video" -> attachmentPopup(
                    this, webView ?: window.decorView,
                    listOf(
                        PopupItem("Rekam video baru", "video"),
                        PopupItem("Pilih dari galeri", "photo")
                    ),
                    onCancel = { cancelFileChooser() }
                ) { which ->
                    if (which == 0) recordVideo() else pickFiles("video/*", multi)
                }
                else -> pickFiles(
                    if (accepts.size == 1 && accepts[0] != "*/*") accepts[0] else "*/*",
                    multi
                )
            }
        } catch (e: Exception) {
            Toast.makeText(this, "Pemilih berkas tidak tersedia di HP ini", Toast.LENGTH_LONG).show()
            cancelFileChooser()
        }
    }

    private fun pickFiles(type: String, multi: Boolean) {
        val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            this.type = type
            if (multi) putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }
        @Suppress("DEPRECATION")
        startActivityForResult(
            Intent.createChooser(intent, "Pilih lampiran"), REQ_FILE_CHOOSER)
    }

    private fun recordVideo() {
        try {
            val dir = File(cacheDir, "kamera").apply { mkdirs() }
            val file = File(dir, "video-${System.currentTimeMillis()}.mp4")
            val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
            val intent = Intent(MediaStore.ACTION_VIDEO_CAPTURE).apply {
                putExtra(MediaStore.EXTRA_OUTPUT, uri)
                addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            if (intent.resolveActivity(packageManager) == null) {
                Toast.makeText(this, "Kamera video tidak tersedia", Toast.LENGTH_LONG).show()
                cancelFileChooser(); return
            }
            cameraVideoFile = file; cameraVideoUri = uri
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_FILE_CHOOSER)
        } catch (e: Exception) {
            Toast.makeText(this, "Rekam video tidak bisa dibuka", Toast.LENGTH_LONG).show()
            cancelFileChooser()
        }
    }

    /** Bridge berbagi: navigator.share halaman -> lembar berbagi Android. */
    inner class ShareBridge {
        @JavascriptInterface
        fun share(title: String, text: String, url: String) {
            if (!isMuseOrAuthHost(hostOf(webView?.url))) return
            runOnUiThread {
                val body = listOf(text, url).filter { it.isNotBlank() }.joinToString("\n")
                val intent = Intent(Intent.ACTION_SEND).apply {
                    type = "text/plain"
                    if (title.isNotBlank()) putExtra(Intent.EXTRA_SUBJECT, title)
                    putExtra(Intent.EXTRA_TEXT, body)
                }
                try {
                    startActivity(Intent.createChooser(intent, "Bagikan"))
                } catch (e: Exception) {
                    Toast.makeText(this@AccountActivity,
                        "Tidak ada aplikasi untuk berbagi", Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != REQ_FILE_CHOOSER) return
        val callback = filePathCallback
        filePathCallback = null
        if (callback == null) return
        var results: Array<Uri>? = null
        if (resultCode == Activity.RESULT_OK) {
            val picked = mutableListOf<Uri>()
            val clip = data?.clipData
            if (clip != null) {
                for (i in 0 until clip.itemCount) {
                    clip.getItemAt(i).uri?.let { picked.add(it) }
                }
            }
            if (picked.isEmpty()) data?.data?.let { picked.add(it) }
            if (picked.isEmpty()) {
                // Hasil kamera: data biasanya kosong, foto ada di berkas
                // tujuan yang disiapkan sebelum pemilih dibuka.
                val f = cameraPhotoFile
                val uri = cameraPhotoUri
                if (f != null && uri != null && f.exists() && f.length() > 0) {
                    picked.add(uri)
                }
                val vf = cameraVideoFile
                val vuri = cameraVideoUri
                if (picked.isEmpty() && vf != null && vuri != null &&
                    vf.exists() && vf.length() > 0) {
                    picked.add(vuri)
                }
            }
            if (picked.isNotEmpty()) results = picked.toTypedArray()
        }
        callback.onReceiveValue(results)
    }

    /** Berikan hanya sumber yang izin Android-nya sudah diizinkan. */
    private fun grantPagePermissions(request: PermissionRequest) {
        val granted = request.resources.filter { res ->
            when (res) {
                PermissionRequest.RESOURCE_AUDIO_CAPTURE ->
                    checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
                        PackageManager.PERMISSION_GRANTED
                PermissionRequest.RESOURCE_VIDEO_CAPTURE ->
                    checkSelfPermission(Manifest.permission.CAMERA) ==
                        PackageManager.PERMISSION_GRANTED
                // Sumber lain (mis. MIDI/protected media) tidak diberikan.
                else -> false
            }
        }
        if (granted.isEmpty()) {
            request.deny()
            Toast.makeText(
                this,
                "Izin mikrofon/kamera belum diizinkan. Aktifkan di " +
                    "Pengaturan HP > Aplikasi > MuseRoom > Izin.",
                Toast.LENGTH_LONG
            ).show()
        } else {
            request.grant(granted.toTypedArray())
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int, permissions: Array<out String>, grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQ_MEDIA_PERMISSION) return
        val request = pendingPermissionRequest
        pendingPermissionRequest = null
        if (request != null) grantPagePermissions(request)
    }

    private fun notifyDownloadDone(name: String) {
        try {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (Build.VERSION.SDK_INT >= 26) {
                nm.createNotificationChannel(NotificationChannel(
                    "unduhan", "Unduhan MuseRoom", NotificationManager.IMPORTANCE_DEFAULT))
            }
            val n = android.app.Notification.Builder(this, "unduhan")
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle("Unduhan selesai")
                .setContentText(name)
                .setAutoCancel(true)
                .build()
            nm.notify((System.currentTimeMillis() % 100000).toInt(), n)
        } catch (e: Exception) { }
    }

    /**
     * Perbaikan halaman: (1) Enter di kotak chat = baris baru, kirim
     * hanya tombol kirim (perilaku HP, bukan desktop); (2) klik tautan
     * unduh blob/data (ekspor Markdown/PDF, file chat) ditangkap dan
     * disimpan lewat bridge, karena WebView tidak mengunduhnya sendiri.
     */
    private fun injectPageFixes(wv: WebView) {
        if (!isMuseOrAuthHost(hostOf(wv.url))) return
        injectLocale(wv)
        val js = """
        (function(){
          if (window.__mrFix) return; window.__mrFix = 1;
          try {
            navigator.canShare = function(){ return true; };
            navigator.share = function(data) {
              data = data || {};
              MuseRoomShare.share(data.title || '', data.text || '', data.url || '');
              return Promise.resolve();
            };
          } catch(e) {}
          document.addEventListener('keydown', function(e){
            if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
            var el = e.target;
            var tag = (el && el.tagName) || '';
            var editable = tag === 'TEXTAREA' ||
              (el && el.isContentEditable);
            if (!editable) return;
            var hint = ((el.getAttribute && (el.getAttribute('placeholder') ||
              el.getAttribute('aria-label') || '')) + ' ' +
              (el.className || '')).toLowerCase();
            var composer = tag === 'TEXTAREA' ||
              /pesan|message|chat|composer|prompt/.test(hint) ||
              el.closest('form') !== null;
            if (!composer) return;
            e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation();
            if (tag === 'TEXTAREA') {
              var s = el.selectionStart, en = el.selectionEnd;
              el.setRangeText('\n', s, en, 'end');
              el.dispatchEvent(new Event('input', {bubbles:true}));
            } else {
              document.execCommand('insertText', false, '\n');
            }
          }, true);
          document.addEventListener('click', function(e){
            var a = e.target && e.target.closest ? e.target.closest('a') : null;
            if (!a) return;
            var href = a.getAttribute('href') || '';
            var dl = a.hasAttribute('download');
            // Lampiran chat sering berupa link file biasa tanpa atribut
            // download; link seperti itu harus diunduh lewat link
            // langsungnya, bukan dinavigasi jadi halaman kosong.
            var fileLink = /\/files\/|\/file\/|\/download|\/attachment/.test(href) ||
              /\.(apk|zip|pdf|md|txt|csv|json|png|jpe?g|gif|webp|mp4|mp3|wav|docx?|xlsx?|pptx?|html?)(\?|#|$)/i.test(href);
            if (!dl && !fileLink && href.indexOf('blob:') !== 0 && href.indexOf('data:') !== 0) return;
            e.preventDefault(); e.stopPropagation();
            var name = a.getAttribute('download') || '';
            if (!name && fileLink) {
              var t = (a.textContent || '').trim().split(/\s+/)[0] || '';
              if (/\.[a-z0-9]{2,5}$/i.test(t)) name = t;
            }
            if (href.indexOf('http') === 0) {
              // Lampiran chat: streaming native lewat jalur akun ini.
              // fetch-blob di halaman gagal kena CORS redirect storage
              // dan berkas besar (APK) meledak jadi base64 raksasa.
              MuseRoomDownload.http(a.href, name);
              return;
            }
            if (!name) name = 'unduhan-museroom';
            fetch(href).then(function(r){
              if(!r.ok) throw new Error('HTTP '+r.status);
              return r.blob();
            }).then(function(b){
              var CH=262144, off=0;
              function step(){
                var slice=b.slice(off, off+CH);
                var rd=new FileReader();
                rd.onloadend=function(){
                  var s=String(rd.result); var i=s.indexOf(',');
                  var last=(off+CH>=b.size);
                  MuseRoomDownload.saveChunk(name, b.type||'',
                    i>=0?s.substring(i+1):'', off===0, last);
                  off+=CH;
                  if(!last) step();
                };
                rd.onerror=function(){MuseRoomDownload.fail('baca blob gagal');};
                rd.readAsDataURL(slice);
              }
              if(b.size===0){
                MuseRoomDownload.saveChunk(name,b.type||'','',true,true);
              } else step();
            }).catch(function(err){ MuseRoomDownload.fail(String(err)); });
          }, true);
        })()
        """.trimIndent()
        wv.evaluateJavascript(js, null)
    }
}

class Slot1Activity : AccountActivity(1)
class Slot2Activity : AccountActivity(2)
class Slot3Activity : AccountActivity(3)
class Slot4Activity : AccountActivity(4)
class Slot5Activity : AccountActivity(5)
class Slot6Activity : AccountActivity(6)
class Slot7Activity : AccountActivity(7)
class Slot8Activity : AccountActivity(8)
