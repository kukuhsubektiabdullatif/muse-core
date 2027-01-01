package id.museroom.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import androidx.core.content.FileProvider
import java.io.File
import java.io.FileOutputStream

/** Satu langkah panduan; [screen] label ilustrasi layar buatan sendiri. */
data class GuideStep(val text: String, val screen: String = "", val tap: String = "")
data class GuideChapter(val title: String, val intro: String, val steps: List<GuideStep>)

/**
 * Satu sumber isi Panduan: halaman di aplikasi dan PDF dibuat dari data
 * yang sama. Gambar ilustrasi langkah buatan sendiri (mockup layar
 * berlabel tombol), bukan screenshot akun berisi rahasia.
 */
object GuideContent {
    val chapters = listOf(
        GuideChapter(
            "1. Cara pakai MuseRoom",
            "Satu akun Muse satu ruangan, jalurnya sendiri. Akun bisa tidur dan " +
                "bangun tanpa login ulang; tidak ada batas angka akun bangun, " +
                "mengikuti kekuatan HP.",
            listOf(
                GuideStep("Ketuk + Tambah akun, beri nama yang mudah dikenali.", "Beranda MuseRoom", "+ Tambah akun"),
                GuideStep("Pasang jalur akun itu: proxy Webshare, VPN, atau Tanpa proxy (ikut jaringan/VPN HP).", "Dialog Jalur jaringan", "Pilih jalur berkotak"),
                GuideStep("Ketuk baris akun dan login sekali. Sesi dan chat terakhir tersimpan di ruangan itu.", "Chat akun", "Login sekali"),
                GuideStep("Ganti akun lewat panah dan avatar di kepala chat yang sempit; akun sebelah tetap bangun.", "Kepala chat", "◀ avatar ▶"),
                GuideStep("Tekan Home lalu ketuk ikon MuseRoom: kembali ke chat seperti ditinggal, bukan dashboard.", "Layar HP", "Ikon MuseRoom"),
                GuideStep("Menu akun: Ganti jalur, Tes kecepatan, Tidurkan/Bangunkan, Hapus akun.", "Menu akun", "⋮"),
                GuideStep("Switch matahari/bulan di kepala beranda mengganti tema Terang/Gelap sekali ketuk.", "Beranda MuseRoom", "Switch tema"),
                GuideStep(
                    "Notifikasi persetujuan: akun yang bangun dan butuh persetujuan mengirim notif " +
                        "berisi detail tindakan. Ketuk panah notif untuk memperluas/menyembunyikan " +
                        "detail, lalu Izinkan, Selalu izinkan (jenis yang sama), atau Tolak langsung " +
                        "dari bar notifikasi tanpa membuka chat.",
                    "Notifikasi Android", "Izinkan · Selalu izinkan · Tolak"
                ),
            )
        ),
        GuideChapter(
            "2. Ambil API key Webshare",
            "Satu API key Webshare memberi satu kelompok 10 proxy yang berbagi " +
                "kuota 1 GB. API key adalah rahasia: jangan kirim ke chat mana pun.",
            listOf(
                GuideStep("Buka webshare.io dan masuk ke akunmu.", "Webshare — masuk", "Log in"),
                GuideStep("Buka menu API Keys di pengaturan akun.", "Webshare — pengaturan", "API Keys"),
                GuideStep("Buat API key baru bila belum ada.", "Webshare — API Keys", "Create / Generate"),
                GuideStep("Salin API key-nya. Simpan baik-baik, jangan ditempel ke chat.", "Webshare — API key", "Copy"),
            )
        ),
        GuideChapter(
            "3. Ambil config WireGuard Proton VPN",
            "Akun Proton gratis: data tanpa kuota, server gratis termasuk Jepang, " +
                "satu koneksi aktif. Berkas .conf berisi kunci privat: jangan " +
                "kirim ke chat mana pun, termasuk ke Muse.",
            listOf(
                GuideStep("Buat akun gratis di protonvpn.com, tanpa kartu.", "Proton VPN — daftar", "Get Proton VPN free"),
                GuideStep("Masuk ke account.protonvpn.com, buka Downloads, lalu WireGuard configuration.", "Proton — Downloads", "WireGuard configuration"),
                GuideStep("Isi nama perangkat, misalnya museroom-jepang. Platform Android.", "Proton — konfigurasi", "Nama + Android"),
                GuideStep("Opsi VPN: NAT-PMP mati, VPN Accelerator nyala.", "Proton — opsi", "VPN Accelerator"),
                GuideStep("Pilih server gratis negara yang kamu butuhkan, misalnya JP-FREE untuk Jepang.", "Proton — server", "JP-FREE"),
                GuideStep("Ketuk Buat, lalu Unduh berkas .conf-nya ke HP.", "Proton — selesai", "Buat → Unduh"),
            )
        ),
        GuideChapter(
            "4. Pasang ke MuseRoom",
            "Proxy dan VPN dipasang per akun. Tiap akun jalurnya sendiri dan " +
                "bisa jalan bersamaan.",
            listOf(
                GuideStep("Proxy: ketuk + Proxy di beranda, tempel API key Webshare. Sepuluh proxy dan meteran resmi muncul otomatis.", "Beranda MuseRoom", "+ Proxy"),
                GuideStep("VPN: ketuk + VPN, pilih berkas .conf Proton dari HP, beri nama. Isi berkas tersimpan terenkripsi dan tidak ditampilkan lagi.", "Pilih berkas", "+ VPN → .conf"),
                GuideStep("Menu akun, Ganti jalur, pilih proxy atau VPN untuk akun itu. Opsi terpakai berbingkai dan bercentang.", "Dialog Jalur jaringan", "Ganti jalur"),
                GuideStep("Buka chat akun itu: kepala chat menunjukkan IP keluar jalurnya. IP Jepang berarti VPN Proton bekerja.", "Kepala chat", "IP keluar"),
                GuideStep("Kalau jalur gagal, halaman tidak dimuat sama sekali supaya tidak bocor keluar jalur. Perbaiki jalurnya atau ganti jalur.", "Layar error", "Coba lagi / Ganti jalur"),
                GuideStep("Satu akun Proton gratis hanya satu koneksi aktif: dua akun Muse VPN bersamaan butuh dua berkas dari dua akun Proton atau penyedia lain.", "Dua ruangan", "Satu koneksi per akun Proton"),
            )
        ),
    )
}

/** Ilustrasi langkah buatan sendiri: mockup layar + tombol yang diketuk. */
class GuideIllustration(ctx: Context, private val screen: String, private val tap: String) : View(ctx) {
    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.color = Palette.SURFACE2
        canvas.drawRoundRect(RectF(0f, 0f, w, h), 28f, 28f, paint)
        // Layar HP sederhana di kiri.
        val pw = h * 0.52f
        paint.color = Palette.BG
        canvas.drawRoundRect(RectF(18f, 14f, 18f + pw, h - 14f), 22f, 22f, paint)
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 3f
        paint.color = Palette.STROKE
        canvas.drawRoundRect(RectF(18f, 14f, 18f + pw, h - 14f), 22f, 22f, paint)
        paint.style = Paint.Style.FILL
        // Baris-baris isi layar.
        paint.color = Palette.STROKE
        var y = 42f
        repeat(3) {
            canvas.drawRoundRect(RectF(34f, y, 18f + pw - 16f, y + 16f), 8f, 8f, paint)
            y += 30f
        }
        // Tombol yang harus diketuk, beraksen + panah nomor.
        paint.color = Palette.ACCENT
        canvas.drawRoundRect(RectF(34f, h - 58f, 18f + pw - 16f, h - 28f), 15f, 15f, paint)
        paint.color = Palette.GOLD
        canvas.drawCircle(18f + pw - 8f, h - 58f, 15f, paint)
        paint.color = 0xFF000000.toInt()
        paint.typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        paint.textSize = 20f
        paint.textAlign = Paint.Align.CENTER
        canvas.drawText("➜", 18f + pw - 8f, h - 51f, paint)
        paint.textAlign = Paint.Align.LEFT
        // Label layar + tombol di kanan.
        paint.color = Palette.TEXT
        paint.textSize = 30f
        drawWrapped(canvas, paint, screen, 36f + pw, 52f, w - pw - 56f, 34f, 2)
        paint.color = Palette.ACCENT
        paint.textSize = 28f
        drawWrapped(canvas, paint, "Ketuk: $tap", 36f + pw, h - 34f, w - pw - 56f, 32f, 2)
    }

    private fun drawWrapped(
        canvas: Canvas, paint: Paint, text: String,
        x: Float, y: Float, maxW: Float, lineH: Float, maxLines: Int
    ) {
        var line = ""
        var yy = y
        var lines = 0
        for (word in text.split(" ")) {
            val trial = if (line.isEmpty()) word else "$line $word"
            if (paint.measureText(trial) > maxW && line.isNotEmpty()) {
                canvas.drawText(line, x, yy, paint)
                yy += lineH; lines++
                if (lines >= maxLines) return
                line = word
            } else line = trial
        }
        if (line.isNotEmpty() && lines < maxLines) canvas.drawText(line, x, yy, paint)
    }
}

class GuideActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Palette.init(this)
        val scroll = ScrollView(this).apply { setBackgroundColor(Palette.BG) }
        val container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(20), dp(16), dp(32))
        }
        scroll.addView(container)
        setContentView(scroll)

        val head = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
        head.addView(iconButton(this, "‹", "Kembali") { finish() })
        head.addView(logoLockup(this, 44).apply {
            (layoutParams as LinearLayout.LayoutParams).leftMargin = dp(10)
        })
        container.addView(head)
        container.addView(spacer(this, 10))
        container.addView(title(this, "Panduan MuseRoom", 26f))
        container.addView(body(
            this,
            "Cara pakai, ambil API key Webshare, ambil config Proton, dan pasang ke aplikasi.",
            muted = true, size = 13f
        ))
        container.addView(spacer(this, 12))
        val pdfRow = row(this)
        pdfRow.addView(accentButton(this, "Buka PDF") { openPdf(share = false) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        pdfRow.addView(ghostButton(this, "Bagikan PDF") { openPdf(share = true) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(8) }
        })
        container.addView(pdfRow)
        container.addView(spacer(this, 16))

        GuideContent.chapters.forEach { chapter ->
            container.addView(sectionTitle(this, chapter.title))
            container.addView(spacer(this, 6))
            container.addView(body(this, chapter.intro, muted = true, size = 13f))
            container.addView(spacer(this, 10))
            chapter.steps.forEachIndexed { i, step ->
                val c = card(this)
                c.addView(title(this, "Langkah ${i + 1}", 14f))
                c.addView(spacer(this, 4))
                c.addView(body(this, step.text, size = 14f))
                if (step.screen.isNotBlank()) {
                    c.addView(spacer(this, 10))
                    c.addView(GuideIllustration(this, step.screen, step.tap).apply {
                        layoutParams = LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT, dp(110)
                        )
                        contentDescription = "Ilustrasi ${step.screen}, ketuk ${step.tap}"
                    })
                }
                container.addView(c)
            }
            container.addView(spacer(this, 8))
        }
    }

    private fun openPdf(share: Boolean) {
        try {
            val file = GuidePdf.write(this)
            val uri = FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
            val intent = if (share) {
                Intent(Intent.ACTION_SEND).apply {
                    type = "application/pdf"
                    putExtra(Intent.EXTRA_STREAM, uri)
                    putExtra(Intent.EXTRA_SUBJECT, "Panduan MuseRoom")
                }
            } else {
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, "application/pdf")
                }
            }
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            startActivity(
                if (share) Intent.createChooser(intent, "Bagikan Panduan MuseRoom") else intent
            )
        } catch (e: Exception) {
            Toast.makeText(
                this,
                "PDF tidak bisa dibuka: ${e.message}. Panduan di halaman ini isinya sama.",
                Toast.LENGTH_LONG
            ).show()
        }
    }
}

/** PDF Panduan dari sumber isi yang sama dengan halaman di aplikasi. */
object GuidePdf {
    fun write(ctx: Context): File {
        val dir = File(ctx.cacheDir, "panduan").apply { mkdirs() }
        val file = File(dir, "Panduan-MuseRoom.pdf")
        val doc = PdfDocument()
        val pageW = 595; val pageH = 842; val margin = 48f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF141A26.toInt() }
        var pageNum = 1
        var page = doc.startPage(PdfDocument.PageInfo.Builder(pageW, pageH, pageNum).create())
        var canvas = page.canvas
        var y = margin

        fun newPage() {
            doc.finishPage(page)
            pageNum++
            page = doc.startPage(PdfDocument.PageInfo.Builder(pageW, pageH, pageNum).create())
            canvas = page.canvas
            y = margin
        }
        fun ensure(height: Float) { if (y + height > pageH - margin) newPage() }
        fun textBlock(text: String, size: Float, bold: Boolean, color: Int, gap: Float = 6f) {
            paint.textSize = size
            paint.color = color
            paint.typeface = Typeface.create(Typeface.DEFAULT, if (bold) Typeface.BOLD else Typeface.NORMAL)
            val maxW = pageW - margin * 2
            var line = ""
            fun flush() {
                if (line.isEmpty()) return
                ensure(size + gap)
                canvas.drawText(line, margin, y + size, paint)
                y += size + gap
                line = ""
            }
            for (word in text.split(" ")) {
                val trial = if (line.isEmpty()) word else "$line $word"
                if (paint.measureText(trial) > maxW && line.isNotEmpty()) {
                    flush(); line = word
                } else line = trial
            }
            flush()
        }
        fun illustration(step: GuideStep) {
            if (step.screen.isBlank()) return
            ensure(92f)
            paint.style = Paint.Style.FILL
            paint.color = 0xFFEAF0FF.toInt()
            canvas.drawRoundRect(RectF(margin, y, pageW - margin, y + 80f), 14f, 14f, paint)
            paint.color = 0xFFFFFFFF.toInt()
            canvas.drawRoundRect(RectF(margin + 14f, y + 10f, margin + 74f, y + 70f), 10f, 10f, paint)
            paint.color = 0xFF2E6BFF.toInt()
            canvas.drawRoundRect(RectF(margin + 22f, y + 48f, margin + 66f, y + 62f), 7f, 7f, paint)
            paint.color = 0xFF141A26.toInt()
            paint.textSize = 13f
            paint.typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            canvas.drawText(step.screen, margin + 92f, y + 34f, paint)
            paint.color = 0xFF2E6BFF.toInt()
            canvas.drawText("Ketuk: ${step.tap}", margin + 92f, y + 56f, paint)
            y += 92f
        }

        textBlock("MUSE ROOM", 30f, true, 0xFF141A26.toInt(), 4f)
        textBlock("Panduan MuseRoom", 22f, true, 0xFF2E6BFF.toInt(), 8f)
        textBlock(
            "Cara pakai, ambil API key Webshare, ambil config WireGuard Proton, " +
                "dan pasang ke aplikasi. API key dan berkas .conf adalah rahasia: " +
                "jangan kirim ke chat mana pun.",
            13f, false, 0xFF5F6B7D.toInt(), 14f
        )
        GuideContent.chapters.forEach { chapter ->
            ensure(70f)
            textBlock(chapter.title, 17f, true, 0xFF141A26.toInt(), 6f)
            textBlock(chapter.intro, 12.5f, false, 0xFF5F6B7D.toInt(), 10f)
            chapter.steps.forEachIndexed { i, step ->
                textBlock("Langkah ${i + 1}. ${step.text}", 12.5f, false, 0xFF141A26.toInt(), 8f)
                illustration(step)
            }
            y += 10f
        }
        doc.finishPage(page)
        FileOutputStream(file).use { doc.writeTo(it) }
        doc.close()
        return file
    }
}
