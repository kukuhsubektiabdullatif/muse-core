package id.museroom.app

import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URL
import org.json.JSONObject

/**
 * Tes kecepatan lewat jalur akun itu sendiri (proxy Webshare / VPN /
 * tanpa proxy), bukan browser cloud Muse. Mengukur unduh, unggah, ping,
 * dan IP keluar melalui proxy HTTP lokal akun (Forwarder) atau langsung.
 * Berkas uji dibatasi supaya tidak membakar kuota Webshare.
 */
object SpeedTest {
    data class Result(
        val downloadMbps: Double,
        val uploadMbps: Double,
        val pingMs: Long,
        val exitIp: String,
        val atUnix: Long,
        val route: String,
        val error: String = "",
    ) {
        fun toJson(): String = JSONObject().apply {
            put("downloadMbps", downloadMbps)
            put("uploadMbps", uploadMbps)
            put("pingMs", pingMs)
            put("exitIp", exitIp)
            put("atUnix", atUnix)
            put("route", route)
            put("error", error)
        }.toString()

        companion object {
            fun fromJson(text: String): Result? = try {
                val o = JSONObject(text)
                Result(
                    o.optDouble("downloadMbps"), o.optDouble("uploadMbps"),
                    o.optLong("pingMs"), o.optString("exitIp"),
                    o.optLong("atUnix"), o.optString("route"),
                    o.optString("error"),
                )
            } catch (e: Exception) { null }
        }
    }

    private fun open(url: String, proxy: Proxy): HttpURLConnection =
        (URL(url).openConnection(proxy) as HttpURLConnection).apply {
            connectTimeout = 15_000
            readTimeout = 30_000
            setRequestProperty("User-Agent", "MuseRoom-SpeedTest")
        }

    /**
     * Jalankan tes. [localPort] > 0 berarti lewat Forwarder akun di
     * 127.0.0.1:localPort; 0 berarti langsung (tanpa proxy/VPN HP).
     * Dipanggil dari thread latar.
     */
    fun run(
        localPort: Int, routeLabel: String,
        onProgress: (String) -> Unit = {}
    ): Result {
        val proxy = if (localPort > 0)
            Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", localPort))
        else Proxy.NO_PROXY
        var ip = ""
        var ping = -1L
        var down = 0.0
        var up = 0.0
        try {
            onProgress("Menyambung lewat jalur akun…")
            // IP keluar + ping dari sambungan pertama.
            val t0 = System.nanoTime()
            val c = open("https://api.ipify.org", proxy)
            ip = c.inputStream.bufferedReader().readText().trim()
            c.disconnect()
            ping = (System.nanoTime() - t0) / 1_000_000

            onProgress("Mengukur unduh… 0%")
            // Unduh ~5 MB dari endpoint uji Cloudflare.
            val bytes = 5_000_000
            val d0 = System.nanoTime()
            val dc = open("https://speed.cloudflare.com/__down?bytes=$bytes", proxy)
            var got = 0L
            val buf = ByteArray(64 * 1024)
            dc.inputStream.use { input ->
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    got += n
                    onProgress("Mengukur unduh… " +
                        (got * 100 / bytes).coerceAtMost(100) + "%")
                }
            }
            dc.disconnect()
            val dSec = (System.nanoTime() - d0) / 1e9
            if (dSec > 0 && got > 0) down = got * 8.0 / dSec / 1e6

            onProgress("Mengukur unggah… 0%")
            // Unggah ~2 MB.
            val upBytes = 2_000_000
            val u0 = System.nanoTime()
            val uc = open("https://speed.cloudflare.com/__up", proxy).apply {
                requestMethod = "POST"
                doOutput = true
                setFixedLengthStreamingMode(upBytes)
                setRequestProperty("Content-Type", "application/octet-stream")
            }
            val chunk = ByteArray(64 * 1024)
            var sent = 0
            uc.outputStream.use { out: OutputStream ->
                while (sent < upBytes) {
                    val n = minOf(chunk.size, upBytes - sent)
                    out.write(chunk, 0, n)
                    sent += n
                    onProgress("Mengukur unggah… " +
                        (sent * 100 / upBytes).coerceAtMost(100) + "%")
                }
                out.flush()
            }
            uc.inputStream.use { it.readBytes() }
            uc.disconnect()
            val uSec = (System.nanoTime() - u0) / 1e9
            if (uSec > 0) up = upBytes * 8.0 / uSec / 1e6
        } catch (e: Exception) {
            return Result(down, up, ping, ip, System.currentTimeMillis() / 1000,
                routeLabel, e.message ?: e.javaClass.simpleName)
        }
        return Result(down, up, ping, ip, System.currentTimeMillis() / 1000, routeLabel)
    }
}
