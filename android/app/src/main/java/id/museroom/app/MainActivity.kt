package id.museroom.app

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.provider.OpenableColumns
import android.os.Build
import android.net.Uri
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.Toast
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.concurrent.Executors

/**
 * Beranda MuseRoom Android, pola account manager premium yang sederhana:
 * kartu akun ringkas (avatar inisial, status bangun/tidur ditulis, kelompok
 * dan sisa kuota, IP keluar terakhir, pemakaian lokal), satu aksi utama
 * Buka chat, aksi sekunder di menu. Kelompok kuota ringkas di beranda;
 * daftar proxy mentah hanya di detail kelompok. Tambah akun dan tambah
 * kelompok selalu terlihat. Pencarian muncul bila isi sudah banyak.
 */
class MainActivity : Activity() {

    private val io = Executors.newSingleThreadExecutor()
    private lateinit var container: LinearLayout
    private var query: String = ""
    private var pendingAvatarAccountId: String = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Palette.init(this)
        Avatar.clearStaleOnce(this)
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
        if (maybeReturnToLastRoom(intent)) return
        val scroll = ScrollView(this).apply { setBackgroundColor(Palette.BG) }
        container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(20), dp(16), dp(32))
        }
        scroll.addView(container)
        // Animasi pembuka hanya buka dingin ke beranda (bukan kembali ke
        // chat terakhir, itu sudah diteruskan di atas). Beranda dimuat
        // paralel di belakangnya; ketuk untuk lewati.
        val isLauncher = intent?.action == Intent.ACTION_MAIN &&
            intent.categories?.contains(Intent.CATEGORY_LAUNCHER) == true
        if (isLauncher && savedInstanceState == null) {
            val frame = android.widget.FrameLayout(this)
            frame.addView(scroll)
            lateinit var splash: android.view.View
            splash = logoSplashOverlay(this) { frame.removeView(splash) }
            frame.addView(splash)
            setContentView(frame)
        } else {
            setContentView(scroll)
        }
        render()
    }

    private val autoSleepHandler = android.os.Handler(android.os.Looper.getMainLooper())
    private val autoSleepTick = object : Runnable {
        override fun run() {
            checkAutoSleep()
            if (::container.isInitialized) render()
            autoSleepHandler.postDelayed(this, 60_000)
        }
    }

    override fun onResume() {
        super.onResume()
        if (::container.isInitialized) render()
        autoSleepHandler.removeCallbacks(autoSleepTick)
        autoSleepHandler.postDelayed(autoSleepTick, 60_000)
    }

    override fun onPause() {
        autoSleepHandler.removeCallbacks(autoSleepTick)
        super.onPause()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        maybeReturnToLastRoom(intent)
    }

    /**
     * Ikon launcher sesudah Home: teruskan ke chat akun terakhir seperti
     * ditinggal, kecuali Kukuh sendiri memilih dashboard lewat tombol
     * kembali in-app (last-room = "dashboard"). Intent bukan launcher
     * (mis. dari goHome) tidak diteruskan.
     */
    private fun maybeReturnToLastRoom(intent: Intent?): Boolean {
        if (intent?.action != Intent.ACTION_MAIN) return false
        if (intent.categories?.contains(Intent.CATEGORY_LAUNCHER) != true) return false
        val last = Store.readLastRoom(this)
        if (last.isBlank() || last == "dashboard") return false
        val account = Store.load(this).accounts.firstOrNull { it.id == last } ?: return false
        openAccount(account)
        return true
    }

    private fun awakeSlots(): Set<Int> {
        val am = getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val procs = am.runningAppProcesses ?: return emptySet()
        return procs.mapNotNull { p ->
            Regex(":slot(\\d+)$").find(p.processName)?.groupValues?.get(1)?.toIntOrNull()
        }.toSet()
    }

    private fun render() {
        val data = Store.load(this)
        data.accounts.forEach { a ->
            Store.readUsage(this, a.id)?.let { (cycle, todayBytes, day) ->
                a.localCycleBytes = cycle
                a.localTodayBytes = todayBytes
                a.localDay = day
            }
        }
        val awake = awakeSlots()
        val q = query.trim().lowercase()
        val accounts = data.accounts.filter { q.isBlank() || it.name.lowercase().contains(q) }
        val groups = data.groups.filter { q.isBlank() || it.name.lowercase().contains(q) }
        container.removeAllViews()

        // Kepala: nama aplikasi + info, tanpa panel uji bukti memenuhi layar.
        val head = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
        // Logo lockup asli ada teks; nomor versi kecil di bawahnya
        // supaya Kukuh langsung tahu sudah update atau belum.
        val logoCol = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        logoCol.addView(logoLockup(this, 54))
        val versionName = try {
            packageManager.getPackageInfo(packageName, 0).versionName
        } catch (e: Exception) { "?" }
        logoCol.addView(body(this, "v$versionName", muted = true, size = 11f).apply {
            setPadding(dp(2), dp(2), 0, 0)
        })
        head.addView(logoCol)
        head.addView(android.view.View(this).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        })
        head.addView(themeSwitch())
        head.addView(iconButton(this, "ⓘ", "Tentang dan bantuan") { startActivity(Intent(this, AboutActivity::class.java)) }.apply {
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { leftMargin = dp(8) }
        })
        container.addView(head)
        container.addView(spacer(this, 10))
        container.addView(accentDivider(this))
        container.addView(spacer(this, 14))

        // Aksi tambah kecil premium: tiga tombol ringkas dibalut satu
        // elemen persegi panjang rounded, tidak memenuhi layar.
        val addWrap = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(6), dp(6), dp(6), dp(6))
            background = android.graphics.drawable.GradientDrawable().apply {
                setColor(Palette.SURFACE)
                cornerRadius = dp(20).toFloat()
                setStroke(dp(1), Palette.STROKE)
            }
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }
        addWrap.addView(premiumAddButton(this, "+ Akun", primary = true) { addAccount(data) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f)
        })
        addWrap.addView(premiumAddButton(this, "+ Proxy") { addGroup(data) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f).apply { leftMargin = dp(6) }
        })
        addWrap.addView(premiumAddButton(this, "+ VPN") { importVpn() }.apply {
            layoutParams = LinearLayout.LayoutParams(0, dp(40), 1f).apply { leftMargin = dp(6) }
        })
        container.addView(addWrap)
        container.addView(spacer(this, 14))

        if (data.accounts.size + data.groups.size > 4) {
            val search = EditText(this).apply {
                hint = "Cari akun atau proxy"
                setText(query)
                setSelection(text.length)
                setTextColor(Palette.TEXT)
                setHintTextColor(Palette.MUTED)
                background = android.graphics.drawable.GradientDrawable().apply {
                    setColor(Palette.SURFACE)
                    cornerRadius = dp(20).toFloat()
                setStroke(dp(1), Palette.STROKE)
                }
                setPadding(dp(16), dp(12), dp(16), dp(12))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = dp(14) }
                addTextChangedListener(object : TextWatcher {
                    override fun afterTextChanged(s: Editable?) {
                        val v = s?.toString().orEmpty()
                        if (v != query) { query = v; render() }
                    }
                    override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                })
            }
            container.addView(search)
            if (search.hasFocus() || query.isNotBlank()) {
                search.requestFocus()
                search.setSelection(search.text.length)
            }
        }

        // --- Akun ---
        container.addView(sectionTitle(this, "Akun"))
        container.addView(spacer(this, 8))
        if (data.accounts.isEmpty()) {
            val c = card(this)
            c.addView(logoLockup(this, 72).apply {
                (layoutParams as LinearLayout.LayoutParams).gravity = Gravity.CENTER_HORIZONTAL
            })
            c.addView(title(this, "Mulai dari sini", 18f))
            c.addView(spacer(this, 6))
            c.addView(body(
                this,
                "1. Tambah proxy, 10 proxy muncul otomatis.\n" +
                    "2. Tambah akun, beri nama yang mudah dikenali.\n" +
                    "3. Kunci satu proxy ke akun itu, atau pilih Jaringan HP " +
                    "supaya akun ikut internet HP apa adanya.\n" +
                    "4. Ketuk baris akun dan login sekali. Sesudah itu sesi dan " +
                    "chat terakhir tersimpan, keluar-masuk tidak mengulang dari awal.",
                muted = true, size = 13f
            ))
            container.addView(c)
        } else if (accounts.isEmpty()) {
            val c = card(this)
            c.addView(body(this, "Tidak ada akun yang cocok dengan pencarian.", muted = true))
            container.addView(c)
        }
        accounts.forEach { account ->
            val vpn = data.vpns.firstOrNull { it.id == account.vpnId }
            val proxy = data.proxies.firstOrNull { it.id == account.proxyId }
            val group = data.groups.firstOrNull { it.id == proxy?.groupId }
            val state = Store.readState(this, account.id)
            val isAwake = account.slot in awake

            // Tata letak presisi sesuai Kukuh: nama di atas avatar,
            // VPN/Proxy/Jaringan HP · status dijejerkan sebaris di kanan
            // avatar paling atas dan terbesar, lalu label jalur dipotong,
            // IP saja, kalimat pemakaian awam. Tinggi baris dikunci
            // supaya kartu tidak melompat saat status berubah.
            val routeWord = when {
                vpn != null -> "VPN"
                account.noProxy -> "Jaringan HP"
                proxy != null -> "Proxy"
                else -> "Belum dikunci"
            }
            val routeColor = when {
                vpn != null -> Palette.ACCENT
                account.noProxy -> Palette.OK
                proxy != null -> 0xFFF2994A.toInt()
                else -> Palette.DANGER
            }
            val c = card(this, routeColor)
            c.isClickable = true
            c.setOnClickListener { openAccount(account) }
            val statusWord = when {
                !isAwake -> "Tidur"
                state.liveKind == "approval" -> "Butuh persetujuan"
                state.liveKind == "working" -> "Sedang bekerja"
                else -> "Bangun"
            }
            val statusColor = when (statusWord) {
                "Tidur" -> Palette.MUTED
                "Butuh persetujuan" -> Palette.GOLD
                else -> Palette.OK
            }
            val shortLabel = when {
                vpn != null -> shortName(vpn.name)
                account.noProxy -> "Jaringan HP"
                proxy != null -> shortName(group?.name ?: "Proxy")
                else -> "atur lewat menu ⋮"
            }
            val usageLine = when {
                vpn != null ->
                    if (account.localTodayBytes > 0)
                        "Data lewat VPN hari ini ${fmtBytes(account.localTodayBytes)}" else ""
                proxy != null ->
                    if (account.localTodayBytes > 0)
                        "Kuota proxy terpakai hari ini ${fmtBytes(account.localTodayBytes)}" else ""
                account.noProxy ->
                    if (account.localTodayBytes > 0)
                        "Data HP/Wi-Fi hari ini ${fmtBytes(account.localTodayBytes)}" else ""
                else -> ""
            }

            val top = row(this).apply { gravity = Gravity.TOP }
            // Kolom kiri presisi: nama tepat di atas avatar, rata tengah.
            val leftCol = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                layoutParams = LinearLayout.LayoutParams(dp(76), ViewGroup.LayoutParams.WRAP_CONTENT)
            }
            leftCol.addView(title(this, account.name, 15f).apply {
                gravity = Gravity.CENTER
                maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(20)
                )
            })
            val avatarWrap = android.widget.FrameLayout(this).apply {
                layoutParams = LinearLayout.LayoutParams(dp(58), dp(58))
                    .apply { topMargin = dp(4); gravity = Gravity.CENTER_HORIZONTAL }
            }
            avatarWrap.addView(museAvatar(this, account.id, 58))
            avatarWrap.addView(android.view.View(this).apply {
                background = android.graphics.drawable.GradientDrawable().apply {
                    shape = android.graphics.drawable.GradientDrawable.OVAL
                    setColor(statusColor)
                    setStroke(dp(2), Palette.SURFACE)
                }
                layoutParams = android.widget.FrameLayout.LayoutParams(dp(14), dp(14)).apply {
                    gravity = Gravity.BOTTOM or Gravity.END
                }
            })
            leftCol.addView(avatarWrap)
            top.addView(leftCol)

            val mid = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { leftMargin = dp(14) }
            }
            // Baris 1: jalur besar + status dalam kolom pill rounded,
            // dijejerkan sebaris di kanan avatar.
            val routeRow = row(this).apply {
                gravity = Gravity.CENTER_VERTICAL
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(28)
                )
            }
            routeRow.addView(android.widget.TextView(this).apply {
                text = routeWord
                setTextColor(routeColor)
                textSize = 20f
                typeface = android.graphics.Typeface.create(
                    android.graphics.Typeface.DEFAULT, android.graphics.Typeface.BOLD
                )
                maxLines = 1
            })
            routeRow.addView(statusPill(this, statusWord, statusColor).apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, dp(24)
                ).apply { leftMargin = dp(8) }
            })
            mid.addView(routeRow)
            // Baris 2: label jalur dipotong beberapa huruf depan saja.
            mid.addView(body(this, shortLabel, muted = true, size = 14f).apply {
                maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(20)
                )
            })
            // Baris 3: IP yang muncul, tanpa label teknis.
            mid.addView(body(this, state.exitIp, muted = true, size = 14f).apply {
                maxLines = 1
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(20)
                )
            })
            // Baris 4: pemakaian bahasa awam.
            mid.addView(body(this, usageLine, muted = true, size = 13f).apply {
                maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, dp(18)
                )
            })
            top.addView(mid)
            top.addView(iconButton(this, "⋮", "Menu akun ${account.name}") {
                accountMenu(data, account, isAwake)
            })
            c.addView(top)
            container.addView(c)
        }
        container.addView(spacer(this, 12))

        // --- Kelompok kuota ringkas, detail dibuka bila perlu ---
        container.addView(sectionTitle(this, "Monitoring"))
        container.addView(spacer(this, 8))
        if (data.groups.isEmpty()) {
            val c = card(this, 0xFFF2994A.toInt())
            c.addView(logoLockup(this, 48).apply {
                (layoutParams as LinearLayout.LayoutParams).gravity = Gravity.CENTER_HORIZONTAL
            })
            c.addView(spacer(this, 8))
            c.addView(body(
                this,
                "Belum ada proxy. Tempel API key Webshare, 10 proxy dan " +
                    "meteran resminya muncul otomatis.",
                muted = true, size = 13f
            ))
            c.addView(spacer(this, 10))
            c.addView(premiumAddButton(this, "+ Proxy") { addGroup(data) }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, dp(40)
                ).apply { gravity = Gravity.CENTER_HORIZONTAL }
            })
            container.addView(c)
        } else if (groups.isEmpty()) {
            val c = card(this)
            c.addView(body(this, "Tidak ada proxy yang cocok dengan pencarian.", muted = true))
            container.addView(c)
        }
        groups.forEach { group ->
            val proxies = data.proxies.filter { it.groupId == group.id }
            val free = proxies.count { p -> data.accounts.none { it.proxyId == p.id } }
            val c = card(this, 0xFFF2994A.toInt())
            c.isClickable = true
            c.setOnClickListener { groupDetail(data, group) }
            val headRow = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
            headRow.addView(title(this, group.name, 17f).apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            headRow.addView(title(
                this,
                if (group.officialOk && group.quotaBytes > 0) fmtBytes(group.remainingBytes())
                else "belum terbaca",
                17f
            ).apply {
                setTextColor(
                    when {
                        !group.officialOk || group.quotaBytes <= 0L -> Palette.MUTED
                        group.percent() >= 95 -> Palette.DANGER
                        group.percent() >= 80 -> Palette.ACCENT
                        else -> Palette.OK
                    }
                )
            })
            headRow.addView(iconButton(this, "⋮", "Menu proxy ${group.name}") {
                groupMenu(data, group)
            }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { leftMargin = dp(8) }
            })
            c.addView(headRow)
            c.addView(body(
                this,
                if (group.officialOk && group.quotaBytes > 0) {
                    "Proxy · sisa ${fmtBytes(group.remainingBytes())} · " +
                        "kembali penuh ${group.periodEnd.take(10)}"
                } else {
                    "Proxy · sisa kuota belum terbaca"
                },
                muted = true, size = 13f
            ))
            if (group.officialOk && group.quotaBytes > 0) {
                c.addView(spacer(this, 8))
                c.addView(ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
                    max = 100
                    progress = group.percent().coerceIn(0, 100)
                    progressTintList = android.content.res.ColorStateList.valueOf(
                        if (group.percent() >= 80) Palette.DANGER else Palette.ACCENT
                    )
                    progressBackgroundTintList =
                        android.content.res.ColorStateList.valueOf(Palette.SURFACE2)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, dp(6)
                    )
                })
            }
            c.addView(spacer(this, 6))
            c.addView(body(
                this,
                "${proxies.size} proxy · $free bebas · ketuk untuk detail",
                muted = true, size = 13f
            ))
            if (group.needsKey) {
                c.addView(body(this, "perlu API key ulang", size = 13f).apply {
                    setTextColor(Palette.DANGER)
                })
            } else if (group.lastError.isNotBlank()) {
                c.addView(body(this, group.lastError, muted = true, size = 12f))
            }
            container.addView(c)
        }
        renderVpns(data)
    }

    /** Kartu profil VPN di bawah Monitoring. */
    private fun renderVpns(data: Store.Data) {
        container.addView(spacer(this, 4))
        container.addView(sectionTitle(this, "VPN"))
        container.addView(spacer(this, 8))
        if (data.vpns.isEmpty()) {
            val c = card(this, Palette.ACCENT)
            c.addView(body(
                this,
                "Belum ada VPN. Impor berkas .conf WireGuard, mis. dari " +
                    "Proton VPN, lalu pasang ke akun lewat Ganti jalur.",
                muted = true, size = 13f
            ))
            c.addView(spacer(this, 10))
            c.addView(premiumAddButton(this, "+ VPN") { importVpn() }.apply {
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, dp(40)
                ).apply { gravity = Gravity.CENTER_HORIZONTAL }
            })
            container.addView(c)
            return
        }
        data.vpns.forEach { vpn ->
            val holder = data.accounts.firstOrNull { it.vpnId == vpn.id }
            val c = card(this, Palette.ACCENT)
            val top = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
            val mid = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            }
            mid.addView(title(this, shortName(vpn.name), 16f).apply { maxLines = 1 })
            mid.addView(body(
                this,
                "VPN · " + (holder?.let { "dipakai ${it.name}" } ?: "bebas"),
                muted = true, size = 13f
            ))
            top.addView(mid)
            top.addView(iconButton(this, "⋮", "Menu VPN ${vpn.name}") {
                optionDialog(this, vpn.name, listOf(DialogOption("Hapus VPN", danger = true))) { _ ->
                        AlertDialog.Builder(this)
                            .setTitle("Hapus VPN ${vpn.name}?")
                            .setMessage("Profil dan konfigurasi terenkripsinya dihapus dari HP ini. Akun yang memakainya kembali belum dikunci.")
                            .setPositiveButton("Hapus") { _, _ ->
                                val fresh = Store.load(this)
                                fresh.accounts.forEach {
                                    if (it.vpnId == vpn.id) { it.vpnId = ""; it.noProxy = false }
                                }
                                fresh.vpns.removeAll { it.id == vpn.id }
                                Store.save(this, fresh)
                                render()
                            }
                            .setNegativeButton("Batal", null)
                            .show()
                }
            })
            c.addView(top)
            container.addView(c)
        }
    }

    /** Nama jalur dipotong beberapa huruf depan saja: VPN002… */
    private fun shortName(name: String): String {
        val clean = name.removeSuffix(".conf").trim()
        return if (clean.length > 8) clean.take(8) + "…" else clean
    }

    /** Detail teknis akun: semua yang dibuang dari kartu awam ada di sini. */
    private fun accountDetail(data: Store.Data, account: Account, isAwake: Boolean) {
        val vpn = data.vpns.firstOrNull { it.id == account.vpnId }
        val proxy = data.proxies.firstOrNull { it.id == account.proxyId }
        val group = data.groups.firstOrNull { it.id == proxy?.groupId }
        val state = Store.readState(this, account.id)
        val speed = Store.readSpeed(this, account.id)
        val text = buildString {
            append("Status: ${if (isAwake) "Bangun" else "Tidur"}")
            if (state.liveStatus.isNotBlank()) append(" · ${state.liveStatus}")
            append("\n")
            when {
                vpn != null -> append("Jalur: VPN ${vpn.name}\nServer: ${vpn.endpoint}\n")
                account.noProxy -> append("Jalur: Jaringan HP (internet HP apa adanya)\n")
                proxy != null -> append("Jalur: Proxy ${group?.name ?: ""} · ${proxy.label()}\n")
                else -> append("Jalur: belum dikunci\n")
            }
            if (state.exitIp.isNotBlank()) append("IP yang muncul: ${state.exitIp}\n")
            append("Zona waktu & bahasa: " + when (account.localeMode) {
                "hp" -> "ikut HP"
                "manual" -> "manual · " +
                    (LocaleProfile.byCode(account.localePreset)?.label ?: account.localePreset)
                else -> "otomatis ikut negara jalur · " +
                    LocaleProfile.shortLabel(account, state.exitCountry)
            } + "\n")
            append("Data terpakai hari ini: ${fmtBytes(account.localTodayBytes)}\n")
            append("Total sejak jalur ini dipasang: ${fmtBytes(account.localCycleBytes)}\n")
            if (group != null && group.officialOk && group.quotaBytes > 0) {
                append(
                    "Sisa kuota grup ${group.name}: ${fmtBytes(group.remainingBytes())}" +
                        ", kembali penuh ${group.periodEnd.take(10)}\n"
                )
            }
            if (speed != null && speed.error.isBlank() && speed.atUnix > 0) {
                append(
                    "Tes kecepatan terakhir: unduh ${"%.1f".format(speed.downloadMbps)} Mbps · " +
                        "unggah ${"%.1f".format(speed.uploadMbps)} Mbps · ping ${speed.pingMs} ms\n"
                )
            }
            append(
                "Auto tidur: " + when {
                    account.keepAwake -> "akun ini dikecualikan (jangan tidurkan otomatis)"
                    Store.autoSleepOn(this@MainActivity) ->
                        "menyala, maksimal ${Store.autoSleepMax(this@MainActivity)} akun bangun, " +
                            "tenggang ${Store.autoSleepGraceMin(this@MainActivity)} menit"
                    else -> "mati, akun bangun terus sampai ditidurkan manual"
                }
            )
        }
        AlertDialog.Builder(this)
            .setTitle("Detail teknis ${account.name}")
            .setMessage(text)
            .setPositiveButton("Tutup", null)
            .show()
    }

    /**
     * Auto tidur: switch di Pengaturan (halaman ⓘ). Nyala = bila akun
     * bangun melebihi batas, yang paling lama tidak disentuh dan sudah
     * lewat tenggang ditidurkan satu per pemeriksaan. Tidak pernah:
     * sedang bekerja, butuh persetujuan, bercentang jangan tidurkan,
     * belum lewat tenggang. Mati = bangun terus sampai manual.
     */
    private fun checkAutoSleep() {
        if (!Store.autoSleepOn(this)) return
        val data = Store.load(this)
        val awake = awakeSlots()
        val awakeAccounts = data.accounts.filter { it.slot in awake }
        val excess = awakeAccounts.size - Store.autoSleepMax(this)
        if (excess <= 0) return
        val now = System.currentTimeMillis() / 1000
        val graceSec = Store.autoSleepGraceMin(this) * 60L
        val recent = Store.recentAccountIds(this, data)
        val candidate = awakeAccounts
            .filter { !it.keepAwake && it.id !in recent }
            .map { it to Store.readState(this, it.id) }
            .filter { (_, st) ->
                // Mode Jalan di latar: yang sedang bekerja/menunggu
                // persetujuan tidak pernah ditidurkan otomatis.
                st.liveKind != "working" && st.liveKind != "approval" &&
                    now - maxOf(st.awakeSinceUnix, st.lastOpenedUnix) >= graceSec &&
                    st.awakeSinceUnix > 0 && now - st.awakeSinceUnix >= graceSec
            }
            .minByOrNull { (_, st) -> st.lastOpenedUnix }
            ?: return
        sleepAccount(candidate.first)
    }

    private fun accountMenu(data: Store.Data, account: Account, isAwake: Boolean) {
        val items = mutableListOf(
            "Tes kecepatan", "Ganti jalur (proxy/VPN)", "Zona waktu & bahasa",
            "Ganti avatar", "Ganti nama",
            "Detail teknis",
            if (account.keepAwake) "✓ Jangan tidurkan otomatis" else "Jangan tidurkan otomatis"
        )
        if (isAwake) items += "Tidurkan"
        items += "Hapus akun"
        optionDialog(
            this, account.name,
            items.map { DialogOption(it, danger = it == "Hapus akun") }
        ) { which ->
                when (items[which]) {
                    "Tes kecepatan" -> speedTest(data, account, isAwake)
                    "Ganti jalur (proxy/VPN)" -> pickRoute(data, account)
                    "Zona waktu & bahasa" -> localeDialog(data, account)
                    "Ganti avatar" -> pickAvatar(account)
                    "Ganti nama" -> renameAccount(data, account)
                    "Detail teknis" -> accountDetail(data, account, isAwake)
                    "Jangan tidurkan otomatis", "✓ Jangan tidurkan otomatis" -> {
                        account.keepAwake = !account.keepAwake
                        Store.save(this, data)
                        toast(
                            if (account.keepAwake)
                                "${account.name} tidak akan ditidurkan otomatis"
                            else "${account.name} boleh ditidurkan otomatis"
                        )
                        render()
                    }
                    "Tidurkan" -> sleepAccount(account)
                    "Hapus akun" -> deleteAccount(data, account)
                }
        }
    }

    /** Zona waktu & bahasa per akun: Otomatis ikut negara jalur
     *  (bawaan), Ikut HP, atau Manual preset negara. Geolokasi tetap
     *  mati permanen. Berlaku saat akun dibuka lagi. */
    private fun localeDialog(data: Store.Data, account: Account) {
        val country = Store.readState(this, account.id).exitCountry
        val autoLabel = LocaleProfile.byCode(country)?.let {
            "Otomatis ikut negara jalur · sekarang ${it.label}"
        } ?: "Otomatis ikut negara jalur"
        val opts = mutableListOf(
            DialogOption(autoLabel, "zona & bahasa mengikuti IP akun ini",
                selected = account.localeMode == "auto"),
            DialogOption("Ikut HP", "zona & bahasa HP apa adanya",
                selected = account.localeMode == "hp"),
        )
        LocaleProfile.presets.forEach { preset ->
            opts += DialogOption("Manual · ${preset.label}", "",
                selected = account.localeMode == "manual" &&
                    account.localePreset == preset.code)
        }
        optionDialog(this, "Zona waktu & bahasa ${account.name}", opts) { which ->
            when (which) {
                0 -> account.localeMode = "auto"
                1 -> account.localeMode = "hp"
                else -> {
                    account.localeMode = "manual"
                    account.localePreset = LocaleProfile.presets[which - 2].code
                }
            }
            Store.save(this, data)
            toast("Zona waktu & bahasa ${account.name}: " +
                LocaleProfile.shortLabel(account, country) +
                ". Berlaku saat akun dibuka lagi.")
            render()
        }
    }

    /**
     * Avatar akun: otomatis tertangkap dari halaman Muse akun itu saat
     * dibuka; menu ini cadangan manual dari galeri, atau kembali ke
     * tangkapan otomatis. Pilihan manual tidak ditimpa tangkapan.
     */
    private fun pickAvatar(account: Account) {
        val manual = getSharedPreferences("ui", MODE_PRIVATE)
            .getBoolean("avatar-manual-${account.id}", false)
        val opts = mutableListOf(
            DialogOption("Pilih gambar dari galeri", "avatar akun ${account.name}"),
            DialogOption(
                "Tangkap otomatis dari akun",
                if (manual) "matikan pilihan manual, tangkap saat akun dibuka"
                else "sudah aktif, tertangkap saat akun dibuka",
                selected = !manual
            )
        )
        optionDialog(this, "Avatar ${account.name}", opts) { which ->
            if (which == 1) {
                getSharedPreferences("ui", MODE_PRIVATE).edit()
                    .putBoolean("avatar-manual-${account.id}", false).apply()
                Avatar.delete(this, account.id)
                toast("Avatar ${account.name} akan tertangkap otomatis saat akun dibuka")
                render()
                return@optionDialog
            }
            pendingAvatarAccountId = account.id
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "image/*"
            }
            try {
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_PICK_AVATAR)
            } catch (e: Exception) {
                toast("Pemilih gambar tidak bisa dibuka di HP ini")
            }
        }
    }

    private fun groupMenu(data: Store.Data, group: QuotaGroup) {
        val items = arrayOf("Lihat detail proxy", "Refresh kuota", "Ganti nama", "Hapus proxy")
        optionDialog(
            this, group.name,
            items.map { DialogOption(it, danger = it == "Hapus proxy") }
        ) { which ->
                when (items[which]) {
                    "Lihat detail proxy" -> groupDetail(data, group)
                    "Refresh kuota" -> refreshGroup(data, group)
                    "Ganti nama" -> renameGroup(data, group)
                    "Hapus proxy" -> deleteGroup(data, group)
                }
        }
    }

    /** Detail kelompok: di sinilah daftar proxy mentah layak tampil. */
    private fun groupDetail(data: Store.Data, group: QuotaGroup) {
        val proxies = data.proxies.filter { it.groupId == group.id }
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(12), dp(20), dp(12))
        }
        box.addView(body(
            this,
            if (group.officialOk && group.quotaBytes > 0) {
                "Sisa resmi ${fmtBytes(group.remainingBytes())} dari ${fmtBytes(group.quotaBytes)}" +
                    " · terpakai ${fmtBytes(group.usedBytes)} (${group.percent()}%)" +
                    " · reset ${group.periodEnd.take(10)}"
            } else "Angka resmi belum terbaca · reset ${group.periodEnd.take(10)}",
            muted = true, size = 13f
        ))
        box.addView(spacer(this, 10))
        proxies.forEach { p ->
            val holder = data.accounts.firstOrNull { it.proxyId == p.id }
            box.addView(body(
                this,
                "${p.label()}  ·  " + (holder?.name ?: "bebas") + if (p.stale) "  ·  diganti" else "",
                muted = holder == null, size = 13f
            ))
        }
        val scroll = ScrollView(this).apply { addView(box) }
        AlertDialog.Builder(this)
            .setTitle(group.name)
            .setView(scroll)
            .setPositiveButton("Refresh kuota") { _, _ -> refreshGroup(data, group) }
            .setNeutralButton("Ganti nama") { _, _ -> renameGroup(data, group) }
            .setNegativeButton("Tutup", null)
            .show()
    }

    private fun sleepAccount(account: Account) {
        sendBroadcast(Intent(AccountActivity.ACTION_SLEEP).apply {
            setPackage(packageName)
            putExtra(AccountActivity.EXTRA_ACCOUNT_ID, account.id)
        })
        toast("${account.name} ditidurkan, sesinya tetap tersimpan")
        container.postDelayed({ render() }, 600)
    }

    private fun renameAccount(data: Store.Data, account: Account) {
        inputDialog("Ganti nama akun", "Nama akun", initial = account.name) { name ->
            if (name.isBlank()) return@inputDialog
            account.name = name
            Store.save(this, data)
            render()
        }
    }

    private fun deleteAccount(data: Store.Data, account: Account) {
        AlertDialog.Builder(this)
            .setTitle("Hapus akun ${account.name}?")
            .setMessage(
                "Kartu akun, hitungan lokal, dan sesi login di slot ini dihapus. " +
                    "Proxy-nya bebas lagi untuk akun lain."
            )
            .setPositiveButton("Hapus") { _, _ ->
                sendBroadcast(Intent(AccountActivity.ACTION_CLEAR_SESSION).apply {
                    setPackage(packageName)
                    putExtra(AccountActivity.EXTRA_ACCOUNT_ID, account.id)
                })
                data.accounts.removeAll { it.id == account.id }
                Store.save(this, data)
                Store.deleteAccountFiles(this, account.id)
                render()
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun openAccount(account: Account) {
        Store.writeLastRoom(this, account.id)
        val cls = when (account.slot) {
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
            putExtra(AccountActivity.EXTRA_ACCOUNT_ID, account.id)
            putExtra(AccountActivity.EXTRA_ACCOUNT_NAME, account.name)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        })
        @Suppress("DEPRECATION")
        overridePendingTransition(android.R.anim.fade_in, android.R.anim.fade_out)
    }

    private fun inputDialog(
        titleText: String, hint: String, password: Boolean = false,
        initial: String = "", onOk: (String) -> Unit
    ) {
        val input = EditText(this).apply {
            this.hint = hint
            if (initial.isNotBlank()) { setText(initial); setSelection(text.length) }
            if (password) inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            setTextColor(Palette.TEXT)
            setHintTextColor(Palette.MUTED)
        }
        AlertDialog.Builder(this)
            .setTitle(titleText)
            .setView(input)
            .setPositiveButton("Simpan") { _, _ -> onOk(input.text.toString().trim()) }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun addAccount(data: Store.Data) {
        if (data.accounts.size >= 8) {
            Toast.makeText(this, "Slot akun penuh (8). Hapus akun dulu.", Toast.LENGTH_LONG).show()
            return
        }
        inputDialog("Tambah akun", "Nama akun, mis. Prabowo") { name ->
            if (name.isBlank()) return@inputDialog
            val used = data.accounts.map { it.slot }.toSet()
            val slot = (1..8).first { it !in used }
            val account = Account(id = Store.newId("akun"), name = name, slot = slot)
            // Pilihan jalur sejak awal: proxy kelompok, atau tanpa proxy
            // ikut jaringan/VPN HP (mis. akun yang hidup di VPN).
            pickRoute(data, account, isNew = true)
        }
    }

    /**
     * Pilihan jalur jaringan akun: tanpa proxy (ikut jaringan/VPN HP)
     * selalu ada, lalu proxy dari Webshare. Dipakai saat tambah
     * akun (isNew, akun baru disimpan sesudah pilihan) dan ganti proxy.
     */
    private fun pickRoute(data: Store.Data, account: Account, isNew: Boolean = false) {
        fun finish() {
            if (isNew && data.accounts.none { it.id == account.id }) data.accounts += account
            Store.save(this, data)
            render()
        }
        // Urutan label: Jaringan HP, profil VPN, proxy Webshare, belum dikunci.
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
        if (isNew) labels += "Belum dikunci (atur nanti)"
        val options = mutableListOf(
            DialogOption(
                "Jaringan HP",
                "Ikut internet HP apa adanya" +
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
        if (isNew) options += DialogOption("Belum dikunci", "Atur nanti")
        optionDialog(this, "Jalur jaringan untuk ${account.name}", options) { which ->
                when {
                    which == 0 -> {
                        account.proxyId = ""
                        account.vpnId = ""
                        account.noProxy = true
                        finish()
                    }
                    isNew && which == labels.lastIndex -> finish()
                    which <= data.vpns.size -> {
                        val chosen = data.vpns[which - 1]
                        account.vpnId = chosen.id
                        account.proxyId = ""
                        account.noProxy = false
                        finish()
                    }
                    else -> {
                        val chosen = data.proxies[which - 1 - data.vpns.size]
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

    /** Impor berkas .conf WireGuard (mis. Proton) jadi profil VPN.
     *  Isi berkas langsung dienkripsi Keystore, tidak ditampilkan lagi. */
    private fun importVpn() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_IMPORT_VPN)
        } catch (e: Exception) {
            toast("Pemilih berkas tidak bisa dibuka di HP ini")
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_PICK_AVATAR) {
            if (resultCode != RESULT_OK) return
            val uri: Uri = data?.data ?: return
            val accountId = pendingAvatarAccountId
            if (accountId.isBlank()) return
            val bmp = try {
                contentResolver.openInputStream(uri)?.use {
                    android.graphics.BitmapFactory.decodeStream(it)
                }
            } catch (e: Exception) { null }
            if (bmp == null || !Avatar.save(this, accountId, bmp)) {
                toast("Gambar avatar tidak terbaca, coba gambar lain")
                return
            }
            getSharedPreferences("ui", MODE_PRIVATE).edit()
                .putBoolean("avatar-manual-$accountId", true).apply()
            toast("Avatar akun diperbarui")
            render()
            return
        }
        if (requestCode != REQ_IMPORT_VPN || resultCode != RESULT_OK) return
        val uri: Uri = data?.data ?: return
        val text = try {
            contentResolver.openInputStream(uri)?.bufferedReader()?.readText().orEmpty()
        } catch (e: Exception) { "" }
        val info = WireGuardConf.parse(text)
        if (info == null) {
            errorDialog(
                "Berkas tidak terbaca",
                "Berkas itu bukan konfigurasi WireGuard yang lengkap " +
                    "(perlu [Interface] PrivateKey+Address dan [Peer] PublicKey+Endpoint). " +
                    "Unduh ulang .conf-nya dari penyedia VPN, lalu impor lagi."
            )
            return
        }
        var suggested = "VPN"
        try {
            contentResolver.query(uri, null, null, null, null)?.use { cursor ->
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0 && cursor.moveToFirst()) {
                    suggested = cursor.getString(idx)
                        .substringBeforeLast('.')
                        .ifBlank { "VPN" }
                }
            }
        } catch (e: Exception) { }
        inputDialog("Nama VPN", "Beri nama, mis. Proton Jepang", initial = suggested) { name ->
            if (name.isBlank()) return@inputDialog
            val fresh = Store.load(this)
            if (fresh.vpns.any { it.name.equals(name, true) }) {
                toast("Nama VPN sudah dipakai")
                return@inputDialog
            }
            fresh.vpns += VpnProfile(
                id = Store.newId("vpn"),
                name = name,
                sealedConf = Crypto.seal(text),
                endpoint = info.endpoint,
            )
            Store.save(this, fresh)
            toast("VPN $name tersimpan terenkripsi. Pasang ke akun lewat Ganti jalur.")
            render()
        }
    }

    private fun addGroup(data: Store.Data) {
        inputDialog("Nama proxy", "Beri nama, mis. pejuang cuan") { name ->
            if (name.isBlank()) return@inputDialog
            if (data.groups.any { it.name.equals(name, true) }) {
                Toast.makeText(this, "Nama proxy sudah dipakai", Toast.LENGTH_LONG).show()
                return@inputDialog
            }
            inputDialog("API key Webshare", "Tempel API key, tidak ditampilkan lagi", password = true) { key ->
                if (key.isBlank()) return@inputDialog
                val hash = Store.sha256Hex(key)
                data.groups.firstOrNull { it.apiKeyHash == hash }?.let {
                    Toast.makeText(this, "API key ini sudah jadi proxy ${it.name}", Toast.LENGTH_LONG).show()
                    return@inputDialog
                }
                toast("Mengambil 10 proxy dan meteran dari Webshare…")
                io.execute {
                    try {
                        val fetched = Webshare.fetchGroup(key)
                        // Semua-atau-gagal: simpan hanya sesudah fetch penuh berhasil.
                        val groupId = Store.newId("kelompok")
                        val group = QuotaGroup(
                            id = groupId,
                            name = name,
                            sealedKey = Crypto.seal(key),
                            apiKeyHash = hash,
                            usedBytes = fetched.usedBytes,
                            quotaBytes = fetched.quotaBytes,
                            projected = fetched.projected,
                            periodStart = fetched.periodStart,
                            periodEnd = fetched.periodEnd,
                            updatedAtUnix = System.currentTimeMillis() / 1000,
                            officialOk = true,
                        )
                        val fresh = Store.load(this)
                        fresh.groups += group
                        fetched.proxies.forEach { fp ->
                            fresh.proxies += ProxyEntry(
                                id = Store.newId("proxy"),
                                groupId = groupId,
                                host = fp.host,
                                port = fp.port,
                                username = fp.username,
                                sealedPassword = Crypto.seal(fp.password),
                            )
                        }
                        Store.save(this, fresh)
                        runOnUiThread {
                            toast("Proxy $name jadi: ${fetched.proxies.size} proxy, sisa ${fmtBytes(group.remainingBytes())}")
                            render()
                        }
                    } catch (e: Exception) {
                        runOnUiThread {
                            errorDialog(
                                "Gagal tambah proxy",
                                e.message ?: e.javaClass.simpleName
                            )
                        }
                    }
                }
            }
        }
    }

    private fun refreshGroup(data: Store.Data, group: QuotaGroup) {
        val key = Crypto.unseal(group.sealedKey)
        if (key == null) {
            group.needsKey = true
            Store.save(this, data)
            render()
            toast("Proxy ${group.name} perlu API key ulang")
            return
        }
        toast("Menyinkronkan ${group.name}…")
        io.execute {
            try {
                val fetched = Webshare.fetchGroup(key)
                val fresh = Store.load(this)
                val g = fresh.groups.firstOrNull { it.id == group.id } ?: return@execute
                g.usedBytes = fetched.usedBytes
                g.quotaBytes = fetched.quotaBytes
                g.projected = fetched.projected
                g.periodStart = fetched.periodStart
                g.periodEnd = fetched.periodEnd
                g.updatedAtUnix = System.currentTimeMillis() / 1000
                g.officialOk = true
                g.lastError = ""
                g.needsKey = false
                // Sinkron proxy: yang baru masuk, yang hilang ditandai diganti,
                // kunci akun tidak dihapus diam-diam.
                val existing = fresh.proxies.filter { it.groupId == g.id }
                val fetchedKeys = fetched.proxies.map { "http://${it.username}@${it.host}:${it.port}" }.toSet()
                val updated = existing.map { p ->
                    if (p.canonicalKey() in fetchedKeys) p.copy(stale = false) else p.copy(stale = true)
                }
                val existingKeys = existing.map { it.canonicalKey() }.toSet()
                val added = fetched.proxies
                    .filter { "http://${it.username}@${it.host}:${it.port}" !in existingKeys }
                    .map { fp ->
                        ProxyEntry(
                            id = Store.newId("proxy"), groupId = g.id,
                            host = fp.host, port = fp.port, username = fp.username,
                            sealedPassword = Crypto.seal(fp.password),
                        )
                    }
                fresh.proxies.removeAll { it.groupId == g.id }
                fresh.proxies += updated + added
                Store.save(this, fresh)
                runOnUiThread {
                    toast("${g.name}: sisa resmi ${fmtBytes(g.remainingBytes())}")
                    render()
                }
            } catch (e: Exception) {
                val fresh = Store.load(this)
                fresh.groups.firstOrNull { it.id == group.id }?.let {
                    it.lastError = "sinkron gagal: ${e.message ?: e.javaClass.simpleName}"
                    Store.save(this, fresh)
                }
                runOnUiThread {
                    errorDialog(
                        "Sinkron ${group.name} gagal",
                        (e.message ?: e.javaClass.simpleName) +
                            "\n\nAngka lama tetap tampil."
                    )
                    render()
                }
            }
        }
    }

    private fun renameGroup(data: Store.Data, group: QuotaGroup) {
        inputDialog("Ganti nama proxy", "Nama proxy", initial = group.name) { name ->
            if (name.isBlank()) return@inputDialog
            if (data.groups.any { it.id != group.id && it.name.equals(name, true) }) {
                toast("Nama proxy sudah dipakai")
                return@inputDialog
            }
            group.name = name
            Store.save(this, data)
            render()
        }
    }

    private fun deleteGroup(data: Store.Data, group: QuotaGroup) {
        AlertDialog.Builder(this)
            .setTitle("Hapus proxy ${group.name}?")
            .setMessage("Proxy ini dilepas dari akun yang memakainya. Akun dan sesinya tetap.")
            .setPositiveButton("Hapus") { _, _ ->
                val removedIds = data.proxies.filter { it.groupId == group.id }.map { it.id }.toSet()
                data.accounts.forEach { if (it.proxyId in removedIds) { it.proxyId = ""; it.noProxy = false } }
                data.proxies.removeAll { it.groupId == group.id }
                data.groups.removeAll { it.id == group.id }
                Store.save(this, data)
                render()
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    /** Error panjang tampil penuh di dialog, bukan toast terpotong. */
    private fun errorDialog(titleText: String, message: String) {
        AlertDialog.Builder(this)
            .setTitle(titleText)
            .setMessage(message)
            .setPositiveButton("Tutup", null)
            .show()
    }

    private fun toast(text: String) =
        Toast.makeText(this, text, Toast.LENGTH_LONG).show()

    /** Switch tema Terang/Gelap sekali ketuk, tanpa popup. */
    private fun themeSwitch(): LinearLayout {
        val wrap = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        wrap.addView(body(this, if (Palette.light) "☀" else "☾", size = 16f))
        val sw = android.widget.Switch(this).apply {
            isChecked = Palette.light
            contentDescription = "Switch tema Terang/Gelap"
            setOnCheckedChangeListener { _, checked ->
                Palette.setMode(this@MainActivity, if (checked) "light" else "dark")
                recreate()
            }
        }
        wrap.addView(sw)
        return wrap
    }

    /**
     * Tes kecepatan lewat jalur akun itu sendiri. Akun bangun dites dari
     * proses slotnya (tunnel yang sudah jalan, tidak menaikkan tunnel
     * kedua); akun tidur dites dari beranda dengan jalur sementara yang
     * diturunkan lagi sesudahnya. Proxy Webshare diperingatkan kuotanya.
     */
    private fun speedTest(data: Store.Data, account: Account, isAwake: Boolean) {
        val vpn = data.vpns.firstOrNull { it.id == account.vpnId }
        val proxy = if (vpn == null && !account.noProxy)
            data.proxies.firstOrNull { it.id == account.proxyId } else null
        if (vpn == null && proxy == null && !account.noProxy) {
            toast("Akun ini belum dikunci ke jalur apa pun. Atur lewat Ganti jalur dulu.")
            return
        }
        val routeLabel = when {
            vpn != null -> "VPN ${vpn.name}"
            proxy != null -> "Proxy ${proxy.label()}"
            else -> "Jaringan HP"
        }
        val warn = if (proxy != null)
            "\n\nJalur ini proxy Webshare: tes memakai sekitar 7 MB kuota kelompoknya."
        else ""
        AlertDialog.Builder(this)
            .setTitle("Tes kecepatan ${account.name}")
            .setMessage("Mengukur unduh, unggah, ping, dan IP keluar lewat $routeLabel.$warn")
            .setPositiveButton("Mulai tes") { _, _ -> runSpeedTest(account, vpn, proxy, isAwake, routeLabel) }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun runSpeedTest(
        account: Account, vpn: VpnProfile?, proxy: ProxyEntry?,
        isAwake: Boolean, routeLabel: String
    ) {
        // Progres tampil selama tes, bukan dialog gagal sesudah menunggu.
        val progressText = body(this, "Menyiapkan jalur…", muted = true, size = 14f)
        val progressBox = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24), dp(16), dp(24), dp(8))
            addView(ProgressBar(this@MainActivity).apply {
                isIndeterminate = true
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { gravity = Gravity.CENTER_HORIZONTAL }
            })
            addView(spacer(this@MainActivity, 12))
            addView(progressText)
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle("Tes kecepatan ${account.name}")
            .setView(progressBox)
            .setCancelable(false)
            .show()
        val onProgress: (String) -> Unit = { stage ->
            runOnUiThread { progressText.text = stage }
        }
        io.execute {
            var tunnel: VpnTunnel? = null
            var fwd: Forwarder? = null
            val result = try {
                val awakePort = if (isAwake)
                    Store.readState(this, account.id).forwarderPort else 0
                val localPort = when {
                    // Akun bangun: tes langsung dari beranda lewat port
                    // forwarder akun yang sudah terpasang di HP yang sama.
                    // Tidak broadcast antarproses, tidak tunnel kedua.
                    isAwake && awakePort > 0 -> awakePort
                    isAwake && account.noProxy -> 0
                    isAwake -> throw IllegalStateException(
                        "jalur akun belum siap, buka chatnya sebentar lalu tes lagi"
                    )
                    vpn != null -> {
                        val conf = Crypto.unseal(vpn.sealedConf)
                            ?: throw IllegalStateException("Konfigurasi VPN tidak terbaca")
                        tunnel = VpnTunnel(this, account.id)
                        val tunnelPort = tunnel!!.start(conf)
                        fwd = Forwarder("127.0.0.1", tunnelPort, "", "") { }
                        fwd!!.start()
                    }
                    proxy != null -> {
                        val password = Crypto.unseal(proxy.sealedPassword)
                            ?: throw IllegalStateException("Password proxy tidak terbaca")
                        fwd = Forwarder(proxy.host, proxy.port, proxy.username, password) { }
                        fwd!!.start()
                    }
                    else -> 0
                }
                SpeedTest.run(localPort, routeLabel, onProgress)
            } catch (e: Exception) {
                SpeedTest.Result(0.0, 0.0, -1, "", System.currentTimeMillis() / 1000,
                    routeLabel, e.message ?: e.javaClass.simpleName)
            } finally {
                try { fwd?.stop() } catch (e: Exception) { }
                try { tunnel?.stop() } catch (e: Exception) { }
            }
            Store.writeSpeed(this, account.id, result)
            runOnUiThread {
                dialog.dismiss()
                showSpeedResult(account, result)
                render()
            }
        }
    }

    private fun showSpeedResult(account: Account, r: SpeedTest.Result) {
        if (r.error.isNotBlank()) {
            errorDialog(
                "Tes kecepatan ${account.name} gagal",
                "Jalur ${r.route}: ${r.error}\n\nChat akun tidak disentuh; " +
                    "cek jalurnya lalu tes lagi."
            )
            return
        }
        AlertDialog.Builder(this)
            .setTitle("Kecepatan ${account.name}")
            .setMessage(
                "Lewat ${r.route}\n\n" +
                    "Unduh: ${"%.1f".format(r.downloadMbps)} Mbps\n" +
                    "Unggah: ${"%.1f".format(r.uploadMbps)} Mbps\n" +
                    "Ping: ${r.pingMs} ms\n" +
                    "IP keluar: ${r.exitIp}"
            )
            .setPositiveButton("Tutup", null)
            .show()
    }

    companion object {
        private const val REQ_IMPORT_VPN = 77
        private const val REQ_PICK_AVATAR = 78
    }
}
