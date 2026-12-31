package id.museroom.app

import android.annotation.SuppressLint
import android.app.Activity
import android.content.ComponentCallbacks2
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Process
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.LinearLayout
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
 * - Sesi terpisah: WebView.setDataDirectorySuffix per slot sebelum WebView
 *   pertama dibuat di proses ini.
 * - Proxy sendiri bersamaan: ProxyController berlaku per proses, jadi
 *   proses ini memasang forwarder lokal akunnya sendiri.
 * - Tanpa batas angka akun bangun: tidur/bangun kondisional mengikuti
 *   tekanan memori HP. Saat Android menekan memori kritis dan akun ini
 *   tidak di depan, proses menidurkan dirinya; sesi tetap tersimpan.
 */
abstract class AccountActivity(private val slot: Int) : Activity() {

    private var webView: WebView? = null
    private var forwarder: Forwarder? = null
    private var accountId: String = ""
    private var accountName: String = ""
    private var localCycle: Long = 0
    private var localToday: Long = 0
    private var localDay: String = ""
    @Volatile private var foreground = false
    private val io = Executors.newSingleThreadExecutor()

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        accountId = intent.getStringExtra(EXTRA_ACCOUNT_ID).orEmpty()
        accountName = intent.getStringExtra(EXTRA_ACCOUNT_NAME).orEmpty()

        // Pisahkan direktori data WebView proses ini sebelum WebView dibuat.
        try {
            WebView.setDataDirectorySuffix("slot$slot")
        } catch (e: Exception) {
            // Proses yang sama dibuka lagi: suffix sudah terpasang.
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

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(12), dp(16), dp(8))
        }
        header.addView(title(this, accountName.ifBlank { "Akun slot $slot" }, 18f))
        val pillText = if (group != null && group.officialOk && group.quotaBytes > 0) {
            "${group.name} sisa ${fmtBytes(group.remainingBytes())} · reset ${group.periodEnd.take(10)}"
        } else if (group != null) {
            "${group.name} · kuota belum terbaca"
        } else {
            "tanpa proxy kelompok"
        }
        val pill = body(this, pillText, muted = true, size = 13f)
        header.addView(pill)
        val ipLine = body(this, "IP keluar: memeriksa…", muted = true, size = 13f)
        header.addView(ipLine)
        root.addView(header)

        val wv = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.cacheMode = WebSettings.LOAD_DEFAULT
            settings.mediaPlaybackRequiresUserGesture = false
            webChromeClient = WebChromeClient()
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView, request: WebResourceRequest
                ): Boolean {
                    val url = request.url
                    val host = url.host.orEmpty().lowercase()
                    val trusted = host == "muse.ai" || host.endsWith(".muse.ai") ||
                        host == "meta.ai" || host.endsWith(".meta.ai") ||
                        host.endsWith("google.com") || host.endsWith("facebook.com") ||
                        host.endsWith("instagram.com") || host.endsWith("apple.com") ||
                        host.endsWith("microsoft.com") || host.endsWith("live.com")
                    return if (trusted || (url.scheme != "http" && url.scheme != "https")) {
                        false
                    } else {
                        // Link eksternal ke browser HP, chat tidak tergantikan.
                        try {
                            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url.toString())))
                            Toast.makeText(
                                this@AccountActivity,
                                "Link $host dibuka di browser", Toast.LENGTH_SHORT
                            ).show()
                        } catch (e: Exception) {
                        }
                        true
                    }
                }
            }
        }
        webView = wv
        root.addView(wv)
        setContentView(root)

        CookieManager.getInstance().setAcceptCookie(true)
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)

        // Pasang proxy akun ini dulu, baru muat chat.
        if (proxy != null) {
            val password = Crypto.unseal(proxy.sealedPassword)
            if (password == null) {
                ipLine.text = "IP keluar: password proxy tidak terbaca, masukkan ulang kelompoknya"
                wv.loadUrl("about:blank")
                return
            }
            val fwd = Forwarder(proxy.host, proxy.port, proxy.username, password) { n ->
                localCycle += n
                if (today() != localDay) { localDay = today(); localToday = 0 }
                localToday += n
            }
            forwarder = fwd
            val localPort = fwd.start()
            applyProxyOverride(localPort) {
                runOnUiThread {
                    wv.loadUrl("https://muse.ai")
                    checkExitIp(localPort, ipLine)
                }
            }
        } else {
            ipLine.text = "IP keluar: langsung (tanpa proxy)"
            wv.loadUrl("https://muse.ai")
            checkExitIp(0, ipLine)
        }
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

    /** Bukti IP keluar lewat jalur akun ini. */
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

    override fun onResume() {
        super.onResume()
        foreground = true
        webView?.onResume()
    }

    override fun onPause() {
        foreground = false
        persistUsage()
        CookieManager.getInstance().flush()
        webView?.onPause()
        super.onPause()
    }

    override fun onDestroy() {
        persistUsage()
        forwarder?.stop()
        webView?.destroy()
        super.onDestroy()
    }

    /**
     * Tidur kondisional mengikuti HP: tanpa batas angka tetap. Bila Android
     * menekan memori kritis dan akun ini tidak sedang dilihat, proses ini
     * menidurkan dirinya. Sesi dan pemakaian lokal sudah tersimpan; membuka
     * akun lagi membangunkannya tanpa login ulang.
     */
    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL && !foreground) {
            persistUsage()
            CookieManager.getInstance().flush()
            finish()
            Process.killProcess(Process.myPid())
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val wv = webView
        if (wv != null && wv.canGoBack()) wv.goBack() else super.onBackPressed()
    }

    companion object {
        const val EXTRA_ACCOUNT_ID = "accountId"
        const val EXTRA_ACCOUNT_NAME = "accountName"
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
