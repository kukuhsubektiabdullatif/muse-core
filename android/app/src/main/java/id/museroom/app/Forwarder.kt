package id.museroom.app

import android.util.Base64
import java.io.InputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong

/**
 * Forwarder proxy lokal per akun, sama peran relay desktop: WebView hanya
 * tahu 127.0.0.1:<port acak>, kredensial Webshare tinggal di proses ini,
 * dan byte yang lewat dihitung sebagai pemakaian lokal akun.
 *
 * Mendukung HTTP CONNECT (https) dan permintaan HTTP biasa yang diteruskan
 * ke proxy Webshare dengan Proxy-Authorization.
 */
class Forwarder(
    private val upstreamHost: String,
    private val upstreamPort: Int,
    private val username: String,
    private val password: String,
    private val onBytes: (Long) -> Unit,
) {
    val totalBytes = AtomicLong(0)
    @Volatile private var running = false
    private var server: ServerSocket? = null
    private val pool = Executors.newCachedThreadPool { r ->
        Thread(r, "museroom-forwarder").apply { isDaemon = true }
    }

    /** Mulai dan kembalikan port lokalnya. */
    fun start(): Int {
        val ss = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        server = ss
        running = true
        pool.execute {
            while (running) {
                try {
                    val client = ss.accept()
                    pool.execute { handle(client) }
                } catch (e: Exception) {
                    if (running) Thread.sleep(50)
                }
            }
        }
        return ss.localPort
    }

    fun stop() {
        running = false
        try { server?.close() } catch (e: Exception) { }
        pool.shutdownNow()
    }

    private fun count(n: Int) {
        if (n > 0) {
            totalBytes.addAndGet(n.toLong())
            onBytes(n.toLong())
        }
    }

    private fun handle(client: Socket) {
        var upstream: Socket? = null
        try {
            client.soTimeout = 30_000
            val cin = client.getInputStream()
            val cout = client.getOutputStream()
            val head = readHead(cin) ?: return
            val firstLine = head.lineSequence().firstOrNull().orEmpty()
            val parts = firstLine.split(" ")
            if (parts.size < 2) return
            val method = parts[0].uppercase()
            val target = parts[1]

            upstream = Socket(upstreamHost, upstreamPort).apply { soTimeout = 60_000 }
            val uin = upstream.getInputStream()
            val uout = upstream.getOutputStream()
            // Username kosong = upstream lokal tanpa auth (proxy HTTP
            // wireproxy di 127.0.0.1 untuk jalur VPN akun ini).
            val auth = if (username.isEmpty()) "" else
                "Proxy-Authorization: Basic " +
                    Base64.encodeToString("$username:$password".toByteArray(), Base64.NO_WRAP) + "\r\n"

            if (method == "CONNECT") {
                // Minta terowongan ke proxy Webshare.
                val req = "CONNECT $target HTTP/1.1\r\nHost: $target\r\n$auth\r\n"
                uout.write(req.toByteArray()); uout.flush()
                count(req.length)
                val respHead = readHead(uin) ?: return
                count(respHead.length)
                if (!respHead.contains(" 200")) {
                    cout.write(respHead.toByteArray()); cout.flush()
                    return
                }
                cout.write("HTTP/1.1 200 Connection Established\r\n\r\n".toByteArray())
                cout.flush()
                pumpBoth(cin, cout, uin, uout)
            } else {
                // HTTP biasa: teruskan apa adanya + header autentikasi proxy.
                val lines = head.split("\r\n").filter {
                    !it.startsWith("Proxy-Authorization:", ignoreCase = true) &&
                        !it.startsWith("Proxy-Connection:", ignoreCase = true)
                }
                val req = (lines.joinToString("\r\n") + "\r\n" + auth + "\r\n")
                uout.write(req.toByteArray()); uout.flush()
                count(req.length)
                pumpBoth(cin, cout, uin, uout)
            }
        } catch (e: Exception) {
            // Koneksi putus adalah hal biasa; tidak dilog isinya.
        } finally {
            try { upstream?.close() } catch (e: Exception) { }
            try { client.close() } catch (e: Exception) { }
        }
    }

    private fun pumpBoth(cin: InputStream, cout: OutputStream, uin: InputStream, uout: OutputStream) {
        val up = Thread {
            try { pump(cin, uout) } catch (e: Exception) { }
            try { uout.flush() } catch (e: Exception) { }
        }.apply { isDaemon = true; start() }
        try { pump(uin, cout) } catch (e: Exception) { }
        try { cout.flush() } catch (e: Exception) { }
        up.interrupt()
    }

    private fun pump(input: InputStream, output: OutputStream) {
        val buf = ByteArray(16 * 1024)
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            output.write(buf, 0, n)
            output.flush()
            count(n)
        }
    }

    /** Baca header sampai baris kosong. Kembalikan teks header tanpa CRLF akhir ganda. */
    private fun readHead(input: InputStream): String? {
        val sb = StringBuilder()
        var matched = 0
        val end = "\r\n\r\n"
        while (sb.length < 64 * 1024) {
            val b = input.read()
            if (b < 0) return if (sb.isEmpty()) null else sb.toString()
            val c = b.toChar()
            sb.append(c)
            matched = if (c == end[matched]) matched + 1 else if (c == '\r') 1 else 0
            if (matched == 4) return sb.dropLast(4).toString()
        }
        return sb.toString()
    }
}
