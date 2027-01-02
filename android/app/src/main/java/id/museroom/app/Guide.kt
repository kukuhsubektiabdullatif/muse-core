package id.museroom.app

import android.app.Activity
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import androidx.core.content.FileProvider
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.io.File
import java.io.FileOutputStream

/** Satu langkah panduan; [image] berkas di assets/guide, data contoh tersamar. */
data class GuideStep(val text: String, val image: String = "", val caption: String = "")
data class GuideChapter(val tab: String, val title: String, val intro: String, val steps: List<GuideStep>)

/**
 * Satu sumber isi Panduan: halaman bertab di aplikasi dan PDF dibuat dari
 * data yang sama. Gambar layar alur sebenarnya dengan data contoh; API key,
 * email, dan isi .conf disamarkan total, tidak pernah ditampilkan.
 */
object GuideContent {
    val chapters = listOf(
        GuideChapter(
            "Cara pakai", "Cara pakai MuseRoom",
            "Satu akun Muse satu ruangan, jalurnya sendiri. Akun bisa tidur dan " +
                "bangun tanpa login ulang; tidak ada batas angka akun bangun, " +
                "mengikuti kekuatan HP.",
            listOf(
                GuideStep("Di beranda, ketuk + Tambah akun.", "pakai-1-beranda.jpg", "Beranda MuseRoom"),
                GuideStep("Beri nama yang mudah dikenali, lalu pasang jalurnya: proxy Webshare, VPN, atau Jaringan HP (internet HP apa adanya).", "pakai-2-tambah-akun.jpg", "Tambah akun"),
                GuideStep("Jalur bisa diganti kapan pun lewat menu akun, Ganti jalur. Opsi terpakai berbingkai dan bercentang.", "pakai-3-jalur.jpg", "Ganti jalur"),
                GuideStep("Ketuk baris akun dan login sekali. Kepala chat sempit menunjukkan nama akun dan IP keluar jalurnya.", "pakai-4-chat.jpg", "Chat akun, IP keluar"),
                GuideStep("Tekan Home lalu ketuk ikon MuseRoom: kembali ke chat seperti ditinggal, bukan dashboard.", "pakai-5-kembali.jpg", "Kembali ke chat"),
                GuideStep("Menu akun berisi Buka chat, Ganti jalur, Zona waktu & bahasa, Tes kecepatan, Tidurkan/Bangunkan, dan Hapus akun.", "pakai-6-menu.jpg", "Menu akun"),
                GuideStep("Zona waktu & bahasa bawaan Otomatis mengikuti negara jalur akun (VPN Jepang berarti Tokyo dan bahasa Jepang). Bisa diganti Manual atau Ikut HP di menu titik tiga akun. Lokasi GPS tidak pernah dipakai.", "pakai-6-menu.jpg", "Zona waktu & bahasa"),
                GuideStep("Tes kecepatan mengukur unduh, unggah, ping, dan IP lewat jalur akun itu sendiri.", "pakai-7-tes.jpg", "Tes kecepatan"),
                GuideStep("Switch matahari/bulan mengganti tema Terang/Gelap. Tombol (i) membuka Tentang dan Panduan ini.", "pakai-8-tema-info.jpg", "Tema dan (i)"),
            )
        ),
        GuideChapter(
            "Webshare", "Ambil API key Webshare",
            "Satu API key Webshare memberi satu kelompok 10 proxy yang berbagi " +
                "kuota 1 GB. API key adalah rahasia: jangan kirim ke chat mana pun.",
            listOf(
                GuideStep("Buka webshare.io dan masuk ke akunmu.", "webshare-1-login.jpg", "Webshare, masuk"),
                GuideStep("Buka pengaturan akun, lalu menu API Keys.", "webshare-2-api-keys.jpg", "Menu API Keys"),
                GuideStep("Buat API key baru bila belum ada.", "webshare-3-create.jpg", "Buat API key"),
                GuideStep("Salin API key-nya. Di gambar ini key disamarkan; key aslimu jangan ditempel ke chat.", "webshare-4-copy.jpg", "Salin API key"),
            )
        ),
        GuideChapter(
            "Proton", "Ambil config WireGuard Proton VPN",
            "Akun Proton gratis: data tanpa kuota, server gratis termasuk Jepang, " +
                "satu koneksi aktif. Berkas .conf berisi kunci privat: jangan " +
                "kirim ke chat mana pun, termasuk ke Muse.",
            listOf(
                GuideStep("Masuk ke account.protonvpn.com, buka Downloads.", "proton-1-downloads.jpg", "Proton, Downloads"),
                GuideStep("Pilih WireGuard configuration.", "proton-2-wireguard.jpg", "WireGuard configuration"),
                GuideStep("Isi nama perangkat, misalnya museroom-jepang. Platform Android.", "proton-3-nama.jpg", "Nama dan platform"),
                GuideStep("Opsi VPN: NAT-PMP mati, VPN Accelerator nyala.", "proton-4-opsi.jpg", "Opsi VPN"),
                GuideStep("Pilih server gratis negara yang kamu butuhkan, misalnya JP-FREE untuk Jepang.", "proton-5-server.jpg", "Pilih server gratis"),
                GuideStep("Ketuk Create, lalu Download berkas .conf-nya ke HP. Isi berkas tidak pernah ditampilkan.", "proton-6-unduh.jpg", "Buat dan unduh .conf"),
            )
        ),
        GuideChapter(
            "Pasang", "Pasang ke MuseRoom",
            "Proxy dan VPN dipasang per akun. Tiap akun jalurnya sendiri dan " +
                "bisa jalan bersamaan.",
            listOf(
                GuideStep("Proxy: ketuk + Proxy di beranda, tempel API key Webshare. Sepuluh proxy dan meteran resmi muncul otomatis.", "pasang-1-proxy.jpg", "Tambah proxy"),
                GuideStep("VPN: ketuk + VPN, pilih berkas .conf Proton dari HP, beri nama. Isinya tersimpan terenkripsi.", "pasang-2-vpn.jpg", "Impor .conf"),
                GuideStep("Menu akun, Ganti jalur, pilih proxy atau VPN untuk akun itu.", "pasang-3-ganti-jalur.jpg", "Pasang jalur ke akun"),
                GuideStep("Buka chat akun itu: IP di kepala chat adalah bukti jalurnya. IP Jepang berarti VPN Proton bekerja. Kalau jalur gagal, halaman tidak dimuat supaya tidak bocor keluar jalur.", "pasang-4-ip.jpg", "Bukti IP keluar"),
            )
        ),
        GuideChapter(
            "Notifikasi", "Notifikasi persetujuan dan selesai",
            "Akun yang bangun dan butuh persetujuan mengirim notif berisi detail " +
                "tindakan. Akun bangun yang selesai bekerja juga mengirim notif " +
                "atas namanya, ketuk untuk membuka chatnya; bisa dimatikan di " +
                "Pengaturan. Akun tidur tidak memantau sampai dibangunkan.",
            listOf(
                GuideStep("Notif muncul atas nama akunnya dengan ringkasan tindakan yang diminta.", "notif-1.jpg", "Notifikasi persetujuan"),
                GuideStep("Perluas notif untuk detail total, lalu Izinkan, Selalu izinkan (jenis yang sama), atau Tolak langsung dari bar notifikasi tanpa membuka chat.", "notif-2.jpg", "Detail dan tombol keputusan"),
                GuideStep("Semua keputusan tercatat di menu chat, Log persetujuan.", "notif-3.jpg", "Log persetujuan"),
            )
        ),
    )
}

fun guideBitmap(ctx: Context, name: String) = try {
    ctx.assets.open("guide/$name").use { BitmapFactory.decodeStream(it) }
} catch (e: Exception) {
    null
}

/** Halaman Tentang dari tombol (i): logo lockup, versi, Panduan, PDF,
 *  Pengaturan, dan Cadangan terenkripsi. Isi Panduan tidak diubah. */
class AboutActivity : Activity() {
    private val io = java.util.concurrent.Executors.newSingleThreadExecutor()
    private var pendingExport: ByteArray? = null
    private var pendingImportBytes: ByteArray? = null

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
        container.addView(head)
        container.addView(spacer(this, 12))
        container.addView(logoLockup(this, 84).apply {
            (layoutParams as LinearLayout.LayoutParams).gravity = Gravity.CENTER_HORIZONTAL
        })
        container.addView(spacer(this, 14))
        val version = try {
            val info = packageManager.getPackageInfo(packageName, 0)
            val code = if (android.os.Build.VERSION.SDK_INT >= 28) {
                info.longVersionCode
            } else {
                @Suppress("DEPRECATION") info.versionCode.toLong()
            }
            "${info.versionName} (build $code)"
        } catch (e: Exception) {
            "?"
        }
        container.addView(body(this, "MuseRoom versi $version", muted = true, size = 13f).apply {
            gravity = Gravity.CENTER
        })
        container.addView(spacer(this, 16))

        container.addView(accentButton(this, "📖  Panduan") {
            startActivity(Intent(this, GuideActivity::class.java))
        }.apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        })
        container.addView(spacer(this, 10))
        val pdfRow = row(this)
        pdfRow.addView(ghostButton(this, "Buka PDF") { openGuidePdf(this, share = false) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        pdfRow.addView(ghostButton(this, "Bagikan PDF") { openGuidePdf(this, share = true) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(8) }
        })
        container.addView(pdfRow)
        container.addView(spacer(this, 18))

        // Pengaturan auto tidur: switch global + batas + tenggang.
        // Mati = akun bangun terus sampai ditidurkan manual.
        val settings = card(this)
        settings.addView(title(this, "Pengaturan", 16f))
        settings.addView(spacer(this, 8))
        val autoRow = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
        val autoTexts = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        autoTexts.addView(body(this, "Auto tidur", size = 15f))
        autoTexts.addView(body(
            this,
            "Bila akun bangun melebihi batas, yang paling lama tidak " +
                "disentuh ditidurkan otomatis. Mati berarti akun bangun " +
                "terus sampai kamu tidurkan sendiri.",
            muted = true, size = 13f
        ))
        autoRow.addView(autoTexts)
        autoRow.addView(android.widget.Switch(this).apply {
            isChecked = Store.autoSleepOn(this@AboutActivity)
            contentDescription = "Switch auto tidur"
            setOnCheckedChangeListener { _, checked ->
                Store.setAutoSleep(this@AboutActivity, on = checked)
                recreate()
            }
        })
        settings.addView(autoRow)
        if (Store.autoSleepOn(this)) {
            settings.addView(spacer(this, 10))
            settings.addView(ghostButton(
                this, "Maksimal akun bangun: ${Store.autoSleepMax(this)}"
            ) {
                optionDialog(
                    this, "Maksimal akun bangun",
                    (2..5).map {
                        DialogOption("$it akun", selected = it == Store.autoSleepMax(this))
                    }
                ) { which ->
                    Store.setAutoSleep(this, max = which + 2)
                    recreate()
                }
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
                )
            })
            settings.addView(spacer(this, 8))
            settings.addView(ghostButton(
                this, "Tenggang sebelum tidur: ${Store.autoSleepGraceMin(this)} menit"
            ) {
                val choices = listOf(5, 10, 15, 30)
                optionDialog(
                    this, "Tenggang sebelum tidur",
                    choices.map {
                        DialogOption(
                            "$it menit",
                            "akun baru bangun diberi waktu dulu",
                            selected = it == Store.autoSleepGraceMin(this)
                        )
                    }
                ) { which ->
                    Store.setAutoSleep(this, grace = choices[which])
                    recreate()
                }
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
                )
            })
            settings.addView(spacer(this, 6))
            settings.addView(body(
                this,
                "Akun yang sedang bekerja, menunggu persetujuan, atau " +
                    "bercentang Jangan tidurkan otomatis tidak pernah " +
                    "ditidurkan otomatis.",
                muted = true, size = 13f
            ))
        }
        settings.addView(spacer(this, 14))
        val doneRow = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
        val doneTexts = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        doneTexts.addView(body(this, "Notifikasi selesai", size = 15f))
        doneTexts.addView(body(
            this,
            "Akun bangun yang selesai bekerja mengirim notif atas namanya; " +
                "ketuk untuk membuka chatnya. Tidak muncul saat chat akun " +
                "itu sedang kamu buka.",
            muted = true, size = 13f
        ))
        doneRow.addView(doneTexts)
        doneRow.addView(android.widget.Switch(this).apply {
            isChecked = Store.doneNotifOn(this@AboutActivity)
            contentDescription = "Switch notifikasi selesai"
            setOnCheckedChangeListener { _, checked ->
                Store.setDoneNotif(this@AboutActivity, checked)
            }
        })
        settings.addView(doneRow)
        settings.addView(spacer(this, 14))
        val bgRow = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
        val bgTexts = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        bgTexts.addView(body(this, "Jalan di latar", size = 15f))
        bgTexts.addView(body(
            this,
            "Akun bangun dijaga tetap bekerja saat kamu pindah aplikasi, " +
                "dengan satu notifikasi senyap berikon logo MuseRoom. " +
                "Baterai lebih boros. Di HP Xiaomi izinkan juga Autostart " +
                "dan baterai Tanpa batasan untuk MuseRoom.",
            muted = true, size = 13f
        ))
        bgRow.addView(bgTexts)
        bgRow.addView(android.widget.Switch(this).apply {
            isChecked = Store.backgroundOn(this@AboutActivity)
            contentDescription = "Switch jalan di latar"
            setOnCheckedChangeListener { _, checked ->
                Store.setBackground(this@AboutActivity, checked)
                Toast.makeText(
                    this@AboutActivity,
                    if (checked) "Jalan di latar menyala untuk akun bangun"
                    else "Jalan di latar mati",
                    Toast.LENGTH_SHORT
                ).show()
            }
        })
        settings.addView(bgRow)
        container.addView(settings)

        // Cadangan terenkripsi untuk pindah HP / install ulang.
        val backup = card(this)
        backup.addView(title(this, "Cadangan", 16f))
        backup.addView(spacer(this, 6))
        backup.addView(body(
            this,
            "Satu berkas terenkripsi kata sandimu berisi akun, proxy, VPN, " +
                "dan pengaturan. Sesi login tidak ikut; sesudah impor, login " +
                "tiap akun sekali lagi. Berkas ini setara kunci akun: simpan " +
                "aman, jangan kirim ke orang lain. Tanpa kata sandi tidak " +
                "bisa dibuka siapa pun, termasuk Muse.",
            muted = true, size = 13f
        ))
        backup.addView(spacer(this, 12))
        val backupRow = row(this)
        backupRow.addView(accentButton(this, "Ekspor cadangan") { exportBackup() }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        backupRow.addView(ghostButton(this, "Impor cadangan") { importBackup() }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(8) }
        })
        backup.addView(backupRow)
        container.addView(backup)

        val webViewVersion = WebViewCompat.getCurrentWebViewPackage(this)?.versionName
            ?: "tidak diketahui"
        val c = card(this)
        c.addView(title(this, "Tentang MuseRoom", 16f))
        c.addView(spacer(this, 6))
        c.addView(body(
            this,
            "Satu akun satu ruangan: sesi login, jalur, dan kuota tiap akun terpisah. " +
                "Login sekali per akun; chat terakhir dipulihkan saat akun dibuka lagi.\n\n" +
                "Status Bangun artinya proses akun sedang hidup di HP. Tidur artinya " +
                "prosesnya berhenti menghemat memori, sesinya tetap tersimpan dan " +
                "membuka akun membangunkannya tanpa login ulang. Tidak ada batas " +
                "angka akun bangun dari HP; auto tidur di Pengaturan yang mengatur.\n\n" +
                "Angka sisa resmi berasal langsung dari Webshare dan mencakup " +
                "pemakaian di luar MuseRoom. Pemakaian lokal adalah hitungan " +
                "MuseRoom di HP ini per akun.\n\n" +
                "WebView HP: $webViewVersion · proxy per proses: " +
                if (WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) {
                    "didukung"
                } else {
                    "tidak didukung"
                },
            muted = true, size = 13f
        ))
        container.addView(c)
    }

    // --- Cadangan terenkripsi (lihat Backup.kt) ---

    private fun passwordField(hint: String) = EditText(this).apply {
        this.hint = hint
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        setTextColor(Palette.TEXT)
        setHintTextColor(Palette.MUTED)
        setSingleLine(true)
    }

    private fun progressDialog(text: String): AlertDialog =
        AlertDialog.Builder(this)
            .setMessage(text)
            .setCancelable(false)
            .show()

    private fun backupError(message: String) {
        AlertDialog.Builder(this)
            .setTitle("Cadangan")
            .setMessage(message)
            .setPositiveButton("Mengerti", null)
            .show()
    }

    private fun exportBackup() {
        val data = Store.load(this)
        if (data.accounts.isEmpty() && data.groups.isEmpty() && data.vpns.isEmpty()) {
            backupError("Belum ada akun, proxy, atau VPN untuk dicadangkan.")
            return
        }
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
        }
        box.addView(body(
            this,
            "Buat kata sandi cadangan (minimal 8 karakter). Kata sandi ini " +
                "satu-satunya kunci berkasnya; lupa berarti cadangan tidak " +
                "bisa dibuka lagi.",
            muted = true, size = 13f
        ))
        val first = passwordField("Kata sandi cadangan")
        val second = passwordField("Ulangi kata sandi")
        box.addView(first)
        box.addView(second)
        AlertDialog.Builder(this)
            .setTitle("Ekspor cadangan")
            .setView(box)
            .setPositiveButton("Buat cadangan") { _, _ ->
                val pw = first.text.toString()
                when {
                    pw.length < 8 ->
                        backupError("Kata sandi minimal 8 karakter. Coba lagi.")
                    pw != second.text.toString() ->
                        backupError("Kata sandi tidak sama. Coba lagi.")
                    else -> {
                        val progress = progressDialog("Membuat cadangan terenkripsi…")
                        io.execute {
                            try {
                                val bytes = Backup.export(this, pw.toCharArray())
                                runOnUiThread {
                                    progress.dismiss()
                                    pendingExport = bytes
                                    chooseExportDestination()
                                }
                            } catch (e: Exception) {
                                runOnUiThread {
                                    progress.dismiss()
                                    backupError(e.message ?: "Cadangan gagal dibuat.")
                                }
                            }
                        }
                    }
                }
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun backupFileName(): String =
        "museroom-cadangan-" +
            java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US)
                .format(java.util.Date()) + ".mrbak"

    private fun chooseExportDestination() {
        optionDialog(
            this, "Cadangan siap",
            listOf(
                DialogOption("Simpan berkas", "pilih folder, mis. Downloads"),
                DialogOption("Bagikan", "kirim ke Drive, Telegram, dan lain-lain"),
            )
        ) { which ->
            val bytes = pendingExport ?: return@optionDialog
            if (which == 0) {
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "application/octet-stream"
                    putExtra(Intent.EXTRA_TITLE, backupFileName())
                }
                try {
                    @Suppress("DEPRECATION")
                    startActivityForResult(intent, REQ_EXPORT_BACKUP)
                } catch (e: Exception) {
                    backupError("Pemilih folder tidak bisa dibuka di HP ini. Pakai Bagikan.")
                }
            } else {
                try {
                    val dir = File(cacheDir, "cadangan").apply { mkdirs() }
                    val file = File(dir, backupFileName())
                    file.writeBytes(bytes)
                    pendingExport = null
                    val uri = FileProvider.getUriForFile(
                        this, "$packageName.fileprovider", file
                    )
                    val intent = Intent(Intent.ACTION_SEND).apply {
                        type = "application/octet-stream"
                        putExtra(Intent.EXTRA_STREAM, uri)
                        putExtra(Intent.EXTRA_SUBJECT, "Cadangan MuseRoom")
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    }
                    startActivity(Intent.createChooser(intent, "Bagikan cadangan MuseRoom"))
                } catch (e: Exception) {
                    backupError("Cadangan tidak bisa dibagikan: ${e.message}")
                }
            }
        }
    }

    private fun importBackup() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_IMPORT_BACKUP)
        } catch (e: Exception) {
            backupError("Pemilih berkas tidak bisa dibuka di HP ini.")
        }
    }

    private fun askImportPassword(bytes: ByteArray) {
        val field = passwordField("Kata sandi cadangan")
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
            addView(field)
        }
        AlertDialog.Builder(this)
            .setTitle("Impor cadangan")
            .setView(box)
            .setPositiveButton("Buka") { _, _ ->
                val pw = field.text.toString()
                if (pw.isEmpty()) {
                    backupError("Isi kata sandi cadangannya dulu.")
                    return@setPositiveButton
                }
                val progress = progressDialog("Membuka cadangan…")
                io.execute {
                    try {
                        val payload = Backup.decrypt(bytes, pw.toCharArray())
                        runOnUiThread {
                            progress.dismiss()
                            previewImport(payload)
                        }
                    } catch (e: Exception) {
                        runOnUiThread {
                            progress.dismiss()
                            backupError(e.message ?: "Cadangan tidak bisa dibuka.")
                        }
                    }
                }
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun previewImport(payload: Backup.Payload) {
        val names = payload.accounts.joinToString(", ") { it.name }
        AlertDialog.Builder(this)
            .setTitle("Isi cadangan")
            .setMessage(
                "Dibuat ${payload.createdAt.ifBlank { "tidak diketahui" }}.\n\n" +
                    "${payload.accounts.size} akun" +
                    (if (names.isNotBlank()) " ($names)" else "") + "\n" +
                    "${payload.groups.size} grup proxy · " +
                    "${payload.proxies.size} proxy · " +
                    "${payload.vpns.size} VPN\n\n" +
                    "Gabung: akun yang namanya sudah ada dilewati, sisanya " +
                    "ditambahkan. Ganti semua: data sekarang diganti isi " +
                    "cadangan. Sesudah impor, login tiap akun sekali lagi."
            )
            .setPositiveButton("Gabung") { _, _ -> applyImport(payload, replace = false) }
            .setNeutralButton("Ganti semua") { _, _ ->
                AlertDialog.Builder(this)
                    .setTitle("Ganti semua data?")
                    .setMessage(
                        "Akun, proxy, dan VPN di HP ini diganti isi cadangan. " +
                            "Tindakan ini tidak bisa dibatalkan."
                    )
                    .setPositiveButton("Ya, ganti semua") { _, _ ->
                        applyImport(payload, replace = true)
                    }
                    .setNegativeButton("Batal", null)
                    .show()
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun applyImport(payload: Backup.Payload, replace: Boolean) {
        val progress = progressDialog("Mengimpor cadangan…")
        io.execute {
            try {
                val result = Backup.apply(this, payload, replace)
                runOnUiThread {
                    progress.dismiss()
                    val skipped = if (result.accountsSkipped > 0) {
                        " ${result.accountsSkipped} akun dilewati (nama sama/slot penuh)."
                    } else ""
                    Toast.makeText(
                        this,
                        "Impor selesai: ${result.accountsAdded} akun, " +
                            "${result.groupsAdded} grup proxy, ${result.vpnsAdded} VPN." +
                            skipped + " Login tiap akun sekali lagi.",
                        Toast.LENGTH_LONG
                    ).show()
                    recreate()
                }
            } catch (e: Exception) {
                runOnUiThread {
                    progress.dismiss()
                    backupError(e.message ?: "Impor gagal. Data lama tidak berubah.")
                }
            }
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != RESULT_OK) {
            if (requestCode == REQ_EXPORT_BACKUP) pendingExport = null
            return
        }
        val uri: Uri = data?.data ?: return
        when (requestCode) {
            REQ_EXPORT_BACKUP -> {
                val bytes = pendingExport
                pendingExport = null
                if (bytes == null) return
                try {
                    contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                        ?: throw IllegalStateException("folder tidak bisa ditulis")
                    Toast.makeText(
                        this, "Cadangan tersimpan. Jaga kata sandinya.",
                        Toast.LENGTH_LONG
                    ).show()
                } catch (e: Exception) {
                    backupError("Cadangan gagal disimpan: ${e.message}")
                }
            }
            REQ_IMPORT_BACKUP -> {
                val bytes = try {
                    contentResolver.openInputStream(uri)?.use { it.readBytes() }
                } catch (e: Exception) {
                    null
                }
                if (bytes == null || bytes.isEmpty()) {
                    backupError("Berkas cadangan tidak terbaca.")
                    return
                }
                pendingImportBytes = bytes
                askImportPassword(bytes)
            }
        }
    }

    companion object {
        private const val REQ_EXPORT_BACKUP = 9101
        private const val REQ_IMPORT_BACKUP = 9102
    }
}

fun openGuidePdf(act: Activity, share: Boolean) {
    try {
        val file = GuidePdf.write(act)
        val uri = FileProvider.getUriForFile(act, "${act.packageName}.fileprovider", file)
        val intent = if (share) {
            Intent(Intent.ACTION_SEND).apply {
                type = "application/pdf"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(Intent.EXTRA_SUBJECT, "Panduan MuseRoom")
            }
        } else {
            Intent(Intent.ACTION_VIEW).apply { setDataAndType(uri, "application/pdf") }
        }
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        act.startActivity(
            if (share) Intent.createChooser(intent, "Bagikan Panduan MuseRoom") else intent
        )
    } catch (e: Exception) {
        Toast.makeText(
            act,
            "PDF tidak bisa dibuka: ${e.message}. Panduan di aplikasi isinya sama.",
            Toast.LENGTH_LONG
        ).show()
    }
}

/** Panduan bertab: Cara pakai | Webshare | Proton | Pasang | Notifikasi. */
class GuideActivity : Activity() {
    private var tabIndex = 0
    private lateinit var tabRow: LinearLayout
    private lateinit var content: LinearLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Palette.init(this)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Palette.BG)
        }
        val head = row(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16), dp(16), dp(16), dp(4))
        }
        head.addView(iconButton(this, "‹", "Kembali") { finish() })
        head.addView(logoLockup(this, 40).apply {
            (layoutParams as LinearLayout.LayoutParams).leftMargin = dp(10)
        })
        root.addView(head)
        root.addView(title(this, "Panduan MuseRoom", 24f).apply {
            setPadding(dp(16), dp(8), dp(16), 0)
        })

        tabRow = row(this).apply { setPadding(dp(16), dp(12), dp(16), dp(8)) }
        val tabScroll = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            addView(tabRow)
        }
        root.addView(tabScroll)

        val scroll = ScrollView(this)
        content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(6), dp(16), dp(32))
        }
        scroll.addView(content)
        root.addView(scroll)
        setContentView(root)
        renderTabs()
        renderChapter()
    }

    private fun renderTabs() {
        tabRow.removeAllViews()
        GuideContent.chapters.forEachIndexed { i, chapter ->
            val selected = i == tabIndex
            val chip = ghostButton(this, chapter.tab) {
                tabIndex = i
                renderTabs()
                renderChapter()
            }
            chip.background = android.graphics.drawable.GradientDrawable().apply {
                setColor(if (selected) Palette.PILL else Palette.SURFACE)
                cornerRadius = dp(22).toFloat()
                setStroke(dp(1), if (selected) Palette.PILL else Palette.STROKE)
            }
            chip.setTextColor(if (selected) Palette.ON_PILL else Palette.TEXT)
            chip.layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { if (i > 0) leftMargin = dp(8) }
            tabRow.addView(chip)
        }
    }

    private fun renderChapter() {
        val chapter = GuideContent.chapters[tabIndex]
        content.removeAllViews()
        content.addView(title(this, chapter.title, 20f))
        content.addView(spacer(this, 6))
        content.addView(body(this, chapter.intro, muted = true, size = 13f))
        content.addView(spacer(this, 14))
        chapter.steps.forEachIndexed { i, step ->
            val c = card(this)
            c.addView(title(this, "Langkah ${i + 1}", 14f))
            c.addView(spacer(this, 4))
            c.addView(body(this, step.text, size = 14f))
            if (step.image.isNotBlank()) {
                c.addView(spacer(this, 10))
                val bmp = guideBitmap(this, step.image)
                if (bmp != null) {
                    c.addView(ImageView(this).apply {
                        setImageBitmap(bmp)
                        adjustViewBounds = true
                        scaleType = ImageView.ScaleType.FIT_CENTER
                        contentDescription = step.caption
                        layoutParams = LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.WRAP_CONTENT
                        )
                        setOnClickListener { zoomImage(step) }
                    })
                    c.addView(spacer(this, 6))
                    c.addView(body(this, "${step.caption} · ketuk gambar untuk perbesar", muted = true, size = 12f))
                }
            }
            content.addView(c)
        }
        val pdfRow = row(this)
        pdfRow.addView(accentButton(this, "Buka PDF") { openGuidePdf(this, share = false) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        pdfRow.addView(ghostButton(this, "Bagikan PDF") { openGuidePdf(this, share = true) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(8) }
        })
        content.addView(pdfRow)
    }

    private fun zoomImage(step: GuideStep) {
        val bmp = guideBitmap(this, step.image) ?: return
        val img = ImageView(this).apply {
            setImageBitmap(bmp)
            adjustViewBounds = true
            scaleType = ImageView.ScaleType.FIT_CENTER
        }
        AlertDialog.Builder(this)
            .setTitle(step.caption)
            .setView(ScrollView(this).apply { addView(img) })
            .setPositiveButton("Tutup", null)
            .show()
    }
}

/** PDF Panduan bergambar dari sumber isi yang sama, urutan tab yang sama. */
object GuidePdf {
    fun write(ctx: Context): File {
        val dir = File(ctx.cacheDir, "panduan").apply { mkdirs() }
        val file = File(dir, "Panduan-MuseRoom.pdf")
        val doc = PdfDocument()
        val pageW = 595; val pageH = 842; val margin = 48f
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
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
            paint.typeface = Typeface.create(
                Typeface.DEFAULT, if (bold) Typeface.BOLD else Typeface.NORMAL
            )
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
        fun imageBlock(step: GuideStep) {
            if (step.image.isBlank()) return
            val bmp = guideBitmap(ctx, step.image) ?: return
            val maxW = pageW - margin * 2
            val maxH = 430f
            val scale = minOf(maxW / bmp.width, maxH / bmp.height)
            val w = bmp.width * scale
            val h = bmp.height * scale
            ensure(h + 26f)
            val x = margin + (maxW - w) / 2f
            canvas.drawBitmap(bmp, null, RectF(x, y, x + w, y + h), paint)
            y += h + 4f
            textBlock(step.caption, 11f, false, 0xFF5F6B7D.toInt(), 12f)
        }

        // Sampul: logo lockup asli di atas hitam.
        LogoAssets.lockup(ctx)?.let { bmp ->
            val w = pageW - margin * 2
            val h = w * bmp.height / bmp.width
            paint.color = 0xFF000000.toInt()
            canvas.drawRoundRect(RectF(margin, y, margin + w, y + h), 16f, 16f, paint)
            canvas.drawBitmap(bmp, null, RectF(margin, y, margin + w, y + h), paint)
            y += h + 22f
        }
        textBlock("Panduan MuseRoom", 24f, true, 0xFF141A26.toInt(), 8f)
        textBlock(
            "Cara pakai, ambil API key Webshare, ambil config WireGuard Proton, " +
                "pasang ke aplikasi, dan notifikasi persetujuan. Gambar memakai data " +
                "contoh; API key, email, dan isi .conf disamarkan. API key dan berkas " +
                ".conf adalah rahasia: jangan kirim ke chat mana pun.",
            13f, false, 0xFF5F6B7D.toInt(), 16f
        )
        GuideContent.chapters.forEach { chapter ->
            ensure(80f)
            textBlock(chapter.title, 18f, true, 0xFF141A26.toInt(), 6f)
            textBlock(chapter.intro, 12.5f, false, 0xFF5F6B7D.toInt(), 12f)
            chapter.steps.forEachIndexed { i, step ->
                textBlock("Langkah ${i + 1}. ${step.text}", 12.5f, false, 0xFF141A26.toInt(), 8f)
                imageBlock(step)
            }
            y += 12f
        }
        doc.finishPage(page)
        FileOutputStream(file).use { doc.writeTo(it) }
        doc.close()
        return file
    }
}
