package id.museroom.app

import android.content.Context
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket

/**
 * VPN WireGuard per akun: tunnel userspace di dalam proses slot akun ini
 * (wireproxy terpin, lihat BAILIAN-WIREPROXY.md), dibuka sebagai proxy
 * HTTP lokal 127.0.0.1. Forwarder lama duduk di depannya untuk menghitung
 * pemakaian lokal, lalu ProxyController mengarahkan WebView akun ini ke
 * forwarder. Tidak memakai slot VPN sistem Android, jadi beberapa akun
 * bisa VPN/proxy berbeda bersamaan.
 *
 * Konfigurasi .conf utuh tersimpan terenkripsi Keystore (Crypto). Berkas
 * runtime hanya hidup selama tunnel jalan: cache proses, izin 0600,
 * dihapus saat berhenti. Kunci privat tidak pernah dilog/ditampilkan.
 */
object WireGuardConf {
    data class Info(val endpoint: String, val address: String)

    /** Validasi longgar tapi tegas: wajib [Interface] PrivateKey+Address
     *  dan [Peer] PublicKey+Endpoint. Null = bukan .conf WireGuard layak. */
    fun parse(text: String): Info? {
        if (text.length > 64 * 1024) return null
        var section = ""
        var privateKey = ""
        var address = ""
        var publicKey = ""
        var endpoint = ""
        for (raw in text.lineSequence()) {
            val line = raw.substringBefore('#').trim()
            if (line.isEmpty()) continue
            if (line.startsWith("[") && line.endsWith("]")) {
                section = line.trim('[', ']').trim().lowercase()
                continue
            }
            val eq = line.indexOf('=')
            if (eq <= 0) continue
            val key = line.substring(0, eq).trim().lowercase()
            val value = line.substring(eq + 1).trim()
            when {
                section == "interface" && key == "privatekey" -> privateKey = value
                section == "interface" && key == "address" -> address = value
                section == "peer" && key == "publickey" -> publicKey = value
                section == "peer" && key == "endpoint" -> endpoint = value
            }
        }
        val b64 = Regex("^[A-Za-z0-9+/]{42,44}={0,2}$")
        if (!b64.matches(privateKey) || !b64.matches(publicKey)) return null
        if (address.isBlank() || endpoint.isBlank() || ':' !in endpoint) return null
        return Info(endpoint = endpoint, address = address)
    }
}

class VpnTunnel(
    private val ctx: Context,
    private val accountId: String,
) {
    private var process: Process? = null
    private var runtimeFile: File? = null
    private val logTail = StringBuilder()

    /** Mulai tunnel, kembalikan port proxy HTTP lokal wireproxy.
     *  Lempar IllegalStateException dengan pesan aman bila gagal. */
    fun start(confText: String): Int {
        val info = WireGuardConf.parse(confText)
            ?: throw IllegalStateException("Berkas VPN akun ini tidak terbaca sebagai konfigurasi WireGuard.")
        val binary = File(ctx.applicationInfo.nativeLibraryDir, "libwireproxy.so")
        if (!binary.exists()) {
            throw IllegalStateException(
                "Komponen VPN tidak ada di APK ini (ABI HP tidak cocok). " +
                    "Pakai jalur proxy atau tanpa proxy dulu."
            )
        }
        val port = freePort()
        // Buang bagian proxy/tunnel bawaan berkas bila ada, lalu tempel
        // proxy HTTP lokal kita. [Interface]/[Peer] dipertahankan apa adanya.
        val cleaned = stripProxySections(confText)
        val runtime = buildString {
            append(cleaned.trimEnd()).append("\n\n")
            append("[http]\n")
            append("BindAddress = 127.0.0.1:").append(port).append("\n")
        }
        val dir = File(ctx.cacheDir, "vpn").apply { mkdirs() }
        val file = File(dir, "wg-$accountId.conf")
        file.writeText(runtime)
        file.setReadable(false, false); file.setReadable(true, true)
        file.setWritable(false, false); file.setWritable(true, true)
        runtimeFile = file

        val proc = ProcessBuilder(binary.absolutePath, "-c", file.absolutePath)
            .redirectErrorStream(true)
            .start()
        process = proc
        Thread {
            try {
                proc.inputStream.bufferedReader().forEachLine { line ->
                    // Saring apa pun yang menyerupai kunci dari log.
                    val safe = line.replace(Regex("[A-Za-z0-9+/]{42,44}={0,2}"), "***")
                    synchronized(logTail) {
                        logTail.append(safe).append('\n')
                        if (logTail.length > 4000) {
                            logTail.delete(0, logTail.length - 4000)
                        }
                    }
                }
            } catch (e: Exception) {
            }
        }.apply { isDaemon = true; start() }

        // Tunggu proxy lokal mendengar (handshake WireGuard terjadi saat
        // koneksi pertama lewat; port terbuka = proses hidup dan config ok).
        val deadline = System.currentTimeMillis() + 12_000
        while (System.currentTimeMillis() < deadline) {
            if (!proc.isAlive) {
                throw IllegalStateException(
                    "Tunnel VPN berhenti saat mulai (endpoint ${info.endpoint}). " +
                        tailSummary()
                )
            }
            try {
                Socket(InetAddress.getByName("127.0.0.1"), port).use { return port }
            } catch (e: Exception) {
                Thread.sleep(200)
            }
        }
        throw IllegalStateException(
            "Tunnel VPN tidak siap dalam 12 detik (endpoint ${info.endpoint}). " +
                tailSummary()
        )
    }

    private fun tailSummary(): String {
        val tail = synchronized(logTail) { logTail.toString().trim() }
        val last = tail.lineSequence().lastOrNull { it.isNotBlank() } ?: return ""
        return "Pesan terakhir: ${last.take(160)}"
    }

    fun stop() {
        try { process?.destroy() } catch (e: Exception) { }
        process = null
        try { runtimeFile?.delete() } catch (e: Exception) { }
        runtimeFile = null
    }

    private fun freePort(): Int =
        ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { it.localPort }

    /** Hapus section [Socks5]/[http]/tunnel dari .conf impor supaya hanya
     *  proxy lokal MuseRoom yang terbuka, bukan bind bawaan berkas. */
    private fun stripProxySections(text: String): String {
        val drop = setOf("socks5", "http", "tcpclienttunnel", "tcpservertunnel", "stdiotunnel", "sni")
        val out = StringBuilder()
        var dropping = false
        for (raw in text.lineSequence()) {
            val line = raw.trim()
            if (line.startsWith("[") && line.endsWith("]")) {
                dropping = line.trim('[', ']').trim().lowercase() in drop
            }
            if (!dropping) out.append(raw).append('\n')
        }
        return out.toString()
    }
}
