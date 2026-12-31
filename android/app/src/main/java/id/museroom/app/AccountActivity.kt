package id.museroom.app

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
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
    /** Jalur yang sedang terpasang di proses ini, untuk deteksi ganti jalur. */
    private var appliedRoute: String = ""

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
        val noProxy = account?.noProxy == true
        appliedRoute = if (noProxy) "tanpa-proxy" else account?.proxyId.orEmpty()
        val proxy = if (noProxy) null
            else data.proxies.firstOrNull { it.id == account?.proxyId }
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
        } else if (noProxy) {
            "Tanpa proxy (ikut jaringan/VPN HP)"
        } else {
            "belum dikunci ke proxy"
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
        header.addView(iconButton(this, "⋮", "Ganti proxy") { pickRouteInChat() })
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
                // Tanpa proxy: bersihkan override proses ini dulu (bisa
                // sisa jalur proxy sebelumnya), baru muat lewat jaringan/
                // VPN HP apa adanya. Pemakaian lokal tidak dihitung di
                // jalur ini karena tidak lewat forwarder.
                ipLine.text = "IP keluar: memeriksa (ikut jaringan/VPN HP)…"
                clearProxyOverride {
                    runOnUiThread {
                        wv.loadUrl(state.lastUrl.takeIf { isRestorable(it) } ?: "https://muse.ai")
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
        val route = if (account?.noProxy == true) "tanpa-proxy" else account?.proxyId.orEmpty()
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
        panel.addView(ghostButton(this, "Ganti proxy") { hideError(); pickRouteInChat() })
        panel.visibility = View.VISIBLE
    }

    private fun hideError() {
        errorPanel?.visibility = View.GONE
    }


    /** Ganti proxy dari dalam chat: pilihan sama seperti beranda,
     *  termasuk tanpa proxy ikut VPN HP. Sesudah ganti, activity dibuat
     *  ulang supaya override proses ini sesuai jalur baru; sesi login dan
     *  URL chat terakhir tetap karena data slot tidak disentuh. */
    private fun pickRouteInChat() {
        val data = Store.load(this)
        val account = data.accounts.firstOrNull { it.id == accountId } ?: return
        fun finish() {
            Store.save(this, data)
            persistAll()
            Toast.makeText(this, "Jalur diganti, memuat ulang chat…", Toast.LENGTH_SHORT).show()
            recreate()
        }
        val labels = mutableListOf(
            "Tanpa proxy (ikut jaringan/VPN HP)" +
                if (account.noProxy) " · dipakai akun ini" else ""
        )
        labels += data.proxies.map { p ->
            val group = data.groups.firstOrNull { it.id == p.groupId }
            val holder = data.accounts.firstOrNull { it.proxyId == p.id && it.id != account.id }
            "${group?.name ?: "-"} · ${p.label()}" +
                when {
                    p.id == account.proxyId -> " · dipakai akun ini"
                    holder != null -> " · dipakai ${holder.name}"
                    else -> " · bebas"
                }
        }
        AlertDialog.Builder(this)
            .setTitle("Jalur jaringan untuk ${account.name}")
            .setItems(labels.toTypedArray()) { _, which ->
                if (which == 0) {
                    if (account.noProxy) return@setItems
                    account.proxyId = ""
                    account.noProxy = true
                    finish()
                } else {
                    val chosen = data.proxies[which - 1]
                    if (chosen.id == account.proxyId) return@setItems
                    val holder = data.accounts.firstOrNull {
                        it.proxyId == chosen.id && it.id != account.id
                    }
                    if (holder == null) {
                        account.proxyId = chosen.id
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
                                account.noProxy = false
                                finish()
                            }
                            .setNegativeButton("Timpa") { _, _ ->
                                holder.proxyId = ""
                                holder.noProxy = false
                                account.proxyId = chosen.id
                                account.noProxy = false
                                finish()
                            }
                            .setNeutralButton("Batal", null)
                            .show()
                    }
                }
            }
            .setNegativeButton("Batal", null)
            .show()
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

    /** Lepas proxy override proses ini; jaringan kembali ikut HP/VPN. */
    private fun clearProxyOverride(done: () -> Unit) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
            done()
            return
        }
        ProxyController.getInstance().clearProxyOverride({ it.run() }, { done() })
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
                "IP keluar: $ip" + if (localPort > 0) " (lewat proxy akun ini)" else " (ikut jaringan/VPN HP)"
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
