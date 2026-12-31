package id.museroom.app

import android.annotation.SuppressLint
import android.app.Activity
import android.content.BroadcastReceiver
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebStorage
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.Toast
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewFeature
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.Executors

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
    private var accountId: String = ""
    private var accountName: String = ""
    private var localCycle: Long = 0
    private var localToday: Long = 0
    private var localDay: String = ""
    private var state = Store.AccountState()
    private var localPort: Int = 0
    private var errorPanel: LinearLayout? = null
    private var loadingBar: ProgressBar? = null
    @Volatile private var foreground = false
    private val io = Executors.newSingleThreadExecutor()

    private val sleepReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.getStringExtra(EXTRA_ACCOUNT_ID) != accountId) return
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
        accountId = intent.getStringExtra(EXTRA_ACCOUNT_ID).orEmpty()
        accountName = intent.getStringExtra(EXTRA_ACCOUNT_NAME).orEmpty()

        // Wajib sebelum WebView/CookieManager apa pun di proses ini.
        try {
            WebView.setDataDirectorySuffix("slot$slot")
        } catch (e: Exception) {
            // Proses yang sama dibuka lagi: suffix sudah terpasang.
        }
        CookieManager.getInstance().setAcceptCookie(true)

        val filter = IntentFilter().apply { addAction(ACTION_SLEEP); addAction(ACTION_CLEAR_SESSION) }
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(sleepReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag")
            registerReceiver(sleepReceiver, filter)
        }

        val data = Store.load(this)
        val account = data.accounts.firstOrNull { it.id == accountId }
        val proxy = data.proxies.firstOrNull { it.id == account?.proxyId }
        val group = data.groups.firstOrNull { it.id == proxy?.groupId }

        val saved = Store.readUsage(this, accountId)
        localDay = today()
        if (saved != null) {
            localCycle = saved.first
            localToday = if (saved.third == localDay) saved.second else 0
        }
        state = Store.readState(this, accountId).copy(
            lastOpenedUnix = System.currentTimeMillis() / 1000,
            awake = true,
        )
        persistState()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }

        // Kepala ringkas: kembali, avatar+nama, muat ulang.
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), dp(8), dp(8), dp(4))
        }
        header.addView(iconButton(this, "‹", "Kembali ke beranda") { goHome() })
        header.addView(avatar(this, accountName, 36).apply {
            (layoutParams as LinearLayout.LayoutParams).leftMargin = dp(4)
        })
        val titles = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(10) }
        }
        titles.addView(title(this, accountName.ifBlank { "Akun slot $slot" }, 17f))
        val pillText = if (group != null && group.officialOk && group.quotaBytes > 0) {
            "${group.name} sisa ${fmtBytes(group.remainingBytes())} · reset ${group.periodEnd.take(10)}"
        } else if (group != null) {
            "${group.name} · kuota belum terbaca"
        } else {
            "tanpa proxy kelompok"
        }
        titles.addView(body(this, pillText, muted = true, size = 12f))
        val ipLine = body(
            this,
            if (state.exitIp.isNotBlank()) "IP keluar terakhir: ${state.exitIp}" else "IP keluar: memeriksa…",
            muted = true, size = 12f,
        )
        titles.addView(ipLine)
        header.addView(titles)
        header.addView(iconButton(this, "↻", "Muat ulang") {
            hideError()
            webView?.reload()
        })
        root.addView(header)

        loadingBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            visibility = View.GONE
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
            webChromeClient = object : WebChromeClient() {
                override fun onProgressChanged(view: WebView, newProgress: Int) {
                    loadingBar?.progress = newProgress
                    loadingBar?.visibility = if (newProgress in 1..99) View.VISIBLE else View.GONE
                }
            }
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView, request: WebResourceRequest
                ): Boolean {
                    val url = request.url
                    if (url.scheme != "http" && url.scheme != "https") return false
                    val host = url.host.orEmpty().lowercase()
                    if (isTrusted(host)) return false
                    // Link eksternal ke browser HP, chat tidak tergantikan.
                    try {
                        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url.toString())))
                        Toast.makeText(
                            this@AccountActivity,
                            "Link $host dibuka di browser", Toast.LENGTH_SHORT
                        ).show()
                    } catch (e: Exception) {
                    }
                    return true
                }

                override fun onPageFinished(view: WebView, url: String) {
                    loadingBar?.visibility = View.GONE
                    rememberUrl(url)
                    CookieManager.getInstance().flush()
                }

                override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                    rememberUrl(url)
                }

                override fun onReceivedError(
                    view: WebView, request: WebResourceRequest, error: WebResourceError
                ) {
                    if (request.isForMainFrame) {
                        showError(
                            "Halaman tidak termuat (${error.description}). " +
                                "Periksa koneksi atau proxy akun ini, lalu coba lagi."
                        )
                    }
                }
            }
        }
        webView = wv
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)
        frame.addView(wv)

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
            // Pasang proxy akun ini dulu, baru muat chat terakhirnya.
            if (proxy != null) {
                val password = Crypto.unseal(proxy.sealedPassword)
                if (password == null) {
                    ipLine.text = "IP keluar: password proxy tidak terbaca"
                    showError(
                        "Password proxy akun ini tidak terbaca. Kembali ke beranda, " +
                            "lalu tambah ulang kelompoknya atau ganti proxy."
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
                        wv.loadUrl(state.lastUrl.takeIf { isRestorable(it) } ?: "https://muse.ai")
                        checkExitIp(localPort, ipLine)
                    }
                }
            } else {
                ipLine.text = "IP keluar: langsung (tanpa proxy)"
                wv.loadUrl(state.lastUrl.takeIf { isRestorable(it) } ?: "https://muse.ai")
                checkExitIp(0, ipLine)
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
        // Akun sama dibuka lagi: cukup ke depan, jangan muat ulang dari awal.
        if (id.isNotBlank() && id != accountId) recreate()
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
        return uri.scheme == "https" &&
            (host == "muse.ai" || host.endsWith(".muse.ai") ||
                host == "meta.ai" || host.endsWith(".meta.ai"))
    }

    private fun rememberUrl(url: String) {
        if (isRestorable(url) && url != state.lastUrl) {
            state = state.copy(lastUrl = url)
            persistState()
        }
    }

    private fun showError(message: String) {
        val panel = errorPanel ?: return
        panel.removeAllViews()
        panel.addView(title(this, "Ada yang tersendat", 18f))
        panel.addView(spacer(this, 8))
        panel.addView(body(this, message, muted = true))
        panel.addView(spacer(this, 16))
        panel.addView(accentButton(this, "Coba lagi") {
            hideError()
            val url = webView?.url?.takeIf { it.startsWith("http") }
                ?: state.lastUrl.takeIf { isRestorable(it) }
                ?: "https://muse.ai"
            webView?.loadUrl(url)
        })
        panel.addView(spacer(this, 8))
        panel.addView(ghostButton(this, "Kembali ke beranda untuk ganti proxy") { goHome() })
        panel.visibility = View.VISIBLE
    }

    private fun hideError() {
        errorPanel?.visibility = View.GONE
    }

    private fun goHome() {
        persistAll()
        finish()
    }

    private fun applyProxyOverride(localPort: Int, done: () -> Unit) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            Toast.makeText(this, "WebView HP ini tidak mendukung proxy override", Toast.LENGTH_LONG).show()
            done()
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

    /** Bukti IP keluar lewat jalur akun ini, disimpan untuk beranda. */
    private fun checkExitIp(localPort: Int, line: android.widget.TextView) {
        io.execute {
            val text = try {
                val proxy = if (localPort > 0) {
                    Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", localPort))
                } else Proxy.NO_PROXY
                val conn = URL("https://api.ipify.org").openConnection(proxy) as HttpURLConnection
                conn.connectTimeout = 15_000
                conn.readTimeout = 15_000
                val ip = conn.inputStream.bufferedReader().readText().trim()
                conn.disconnect()
                state = state.copy(exitIp = ip)
                persistState()
                "IP keluar: $ip" + if (localPort > 0) " (lewat proxy akun ini)" else " (langsung)"
            } catch (e: Exception) {
                "IP keluar: gagal diperiksa (${e.javaClass.simpleName})"
            }
            runOnUiThread { line.text = text }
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
        state = state.copy(awake = false)
        persistAll()
        finish()
        Process.killProcess(Process.myPid())
    }

    override fun onResume() {
        super.onResume()
        foreground = true
        state = state.copy(awake = true, lastOpenedUnix = System.currentTimeMillis() / 1000)
        persistState()
        webView?.onResume()
    }

    override fun onPause() {
        foreground = false
        persistAll()
        webView?.onPause()
        super.onPause()
    }

    override fun onDestroy() {
        state = state.copy(awake = false)
        persistAll()
        try { unregisterReceiver(sleepReceiver) } catch (e: Exception) { }
        forwarder?.stop()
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
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL && !foreground) {
            sleepNow()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val wv = webView
        if (wv != null && wv.canGoBack()) wv.goBack() else goHome()
    }

    companion object {
        const val EXTRA_ACCOUNT_ID = "accountId"
        const val EXTRA_ACCOUNT_NAME = "accountName"
        const val ACTION_SLEEP = "id.museroom.app.SLEEP_ACCOUNT"
        const val ACTION_CLEAR_SESSION = "id.museroom.app.CLEAR_SESSION"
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
