package id.museroom.app

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
        val scroll = ScrollView(this).apply { setBackgroundColor(Palette.BG) }
        container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(20), dp(16), dp(32))
        }
        scroll.addView(container)
        setContentView(scroll)
        render()
    }

    override fun onResume() {
        super.onResume()
        if (::container.isInitialized) render()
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
        val headText = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }
        headText.addView(title(this, "MuseRoom", 26f))
        headText.addView(body(this, "Satu akun satu ruangan, proxy dan kuotanya sendiri.", muted = true, size = 13f))
        head.addView(headText)
        head.addView(iconButton(this, "ⓘ", "Tentang dan bantuan") { showInfo() })
        container.addView(head)
        container.addView(spacer(this, 14))

        // Aksi tambah selalu jelas dan terpisah dari membuka akun.
        val addRow = row(this)
        addRow.addView(accentButton(this, "+ Tambah akun") { addAccount(data) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        })
        addRow.addView(ghostButton(this, "+ Kelompok Webshare") { addGroup(data) }.apply {
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                .apply { leftMargin = dp(8) }
        })
        container.addView(addRow)
        container.addView(spacer(this, 14))

        if (data.accounts.size + data.groups.size > 4) {
            val search = EditText(this).apply {
                hint = "Cari akun atau kelompok"
                setText(query)
                setSelection(text.length)
                setTextColor(Palette.TEXT)
                setHintTextColor(Palette.MUTED)
                background = android.graphics.drawable.GradientDrawable().apply {
                    setColor(Palette.SURFACE)
                    cornerRadius = dp(12).toFloat()
                }
                setPadding(dp(14), dp(12), dp(14), dp(12))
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
        container.addView(title(this, "Akun", 18f))
        container.addView(spacer(this, 8))
        if (data.accounts.isEmpty()) {
            val c = card(this)
            c.addView(title(this, "Mulai dari sini", 16f))
            c.addView(spacer(this, 6))
            c.addView(body(
                this,
                "1. Tambah kelompok Webshare, 10 proxy muncul otomatis.\n" +
                    "2. Tambah akun, beri nama yang mudah dikenali.\n" +
                    "3. Kunci satu proxy ke akun itu, atau pilih Tanpa proxy " +
                    "supaya akun ikut jaringan/VPN HP.\n" +
                    "4. Ketuk Buka chat dan login sekali. Sesudah itu sesi dan " +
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
            val proxy = data.proxies.firstOrNull { it.id == account.proxyId }
            val group = data.groups.firstOrNull { it.id == proxy?.groupId }
            val state = Store.readState(this, account.id)
            val isAwake = account.slot in awake
            val c = card(this)
            c.isClickable = true
            c.setOnClickListener { openAccount(account) }

            val top = row(this).apply { gravity = Gravity.CENTER_VERTICAL }
            top.addView(avatar(this, account.name))
            val mid = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { leftMargin = dp(12) }
            }
            mid.addView(title(this, account.name, 17f))
            mid.addView(body(
                this,
                (if (isAwake) "● Bangun" else "○ Tidur") + " · " + when {
                    account.noProxy -> "Tanpa proxy (ikut jaringan/VPN HP)"
                    proxy == null -> "belum dikunci ke proxy"
                    group != null && group.officialOk && group.quotaBytes > 0 ->
                        "${group.name} sisa ${fmtBytes(group.remainingBytes())}"
                    group != null -> "${group.name} · kuota belum terbaca"
                    else -> "proxy tanpa kelompok"
                },
                muted = true, size = 13f
            ).apply {
                if (isAwake) setTextColor(Palette.OK)
            })
            top.addView(mid)
            top.addView(iconButton(this, "⋮", "Menu akun ${account.name}") {
                accountMenu(data, account, isAwake)
            })
            c.addView(top)
            c.addView(spacer(this, 8))
            c.addView(body(
                this,
                buildString {
                    if (state.exitIp.isNotBlank()) append("IP keluar terakhir ${state.exitIp} · ")
                    if (account.noProxy) {
                        append("pemakaian lokal tidak dihitung (tanpa proxy)")
                    } else {
                        append("lokal hari ini ${fmtBytes(account.localTodayBytes)}")
                        append(" · siklus ${fmtBytes(account.localCycleBytes)}")
                    }
                },
                muted = true, size = 13f
            ))
            c.addView(spacer(this, 10))
            c.addView(accentButton(this, "Buka chat") { openAccount(account) })
            container.addView(c)
        }
        container.addView(spacer(this, 12))

        // --- Kelompok kuota ringkas, detail dibuka bila perlu ---
        container.addView(title(this, "Kelompok kuota", 18f))
        container.addView(spacer(this, 8))
        if (data.groups.isEmpty()) {
            val c = card(this)
            c.addView(body(
                this,
                "Belum ada kelompok. Ketuk + Kelompok Webshare di atas, tempel API key, " +
                    "10 proxy dan meteran resminya muncul otomatis.",
                muted = true, size = 13f
            ))
            container.addView(c)
        } else if (groups.isEmpty()) {
            val c = card(this)
            c.addView(body(this, "Tidak ada kelompok yang cocok dengan pencarian.", muted = true))
            container.addView(c)
        }
        groups.forEach { group ->
            val proxies = data.proxies.filter { it.groupId == group.id }
            val free = proxies.count { p -> data.accounts.none { it.proxyId == p.id } }
            val c = card(this)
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
            headRow.addView(iconButton(this, "⋮", "Menu kelompok ${group.name}") {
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
                    "sisa resmi Webshare · terpakai ${fmtBytes(group.usedBytes)} (${group.percent()}%)" +
                        (if (group.projected) " proyeksi" else "") +
                        " · reset ${group.periodEnd.take(10)}"
                } else {
                    "resmi belum terbaca · reset ${group.periodEnd.take(10)}"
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
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, dp(6)
                    )
                })
            }
            val localTotal = data.accounts
                .filter { a -> proxies.any { it.id == a.proxyId } }
                .sumOf { it.localCycleBytes }
            c.addView(spacer(this, 6))
            c.addView(body(
                this,
                "${proxies.size} proxy · $free bebas · pemakaian lokal Muse ${fmtBytes(localTotal)}" +
                    " · ketuk untuk detail",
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
    }

    private fun accountMenu(data: Store.Data, account: Account, isAwake: Boolean) {
        val items = mutableListOf("Ganti proxy", "Ganti nama")
        if (isAwake) items += "Tidurkan"
        items += "Hapus akun"
        AlertDialog.Builder(this)
            .setTitle(account.name)
            .setItems(items.toTypedArray()) { _, which ->
                when (items[which]) {
                    "Ganti proxy" -> pickRoute(data, account)
                    "Ganti nama" -> renameAccount(data, account)
                    "Tidurkan" -> sleepAccount(account)
                    "Hapus akun" -> deleteAccount(data, account)
                }
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun groupMenu(data: Store.Data, group: QuotaGroup) {
        val items = arrayOf("Lihat detail proxy", "Refresh kuota", "Ganti nama", "Hapus kelompok")
        AlertDialog.Builder(this)
            .setTitle(group.name)
            .setItems(items) { _, which ->
                when (items[which]) {
                    "Lihat detail proxy" -> groupDetail(data, group)
                    "Refresh kuota" -> refreshGroup(data, group)
                    "Ganti nama" -> renameGroup(data, group)
                    "Hapus kelompok" -> deleteGroup(data, group)
                }
            }
            .setNegativeButton("Batal", null)
            .show()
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

    private fun showInfo() {
        val webViewVersion = WebViewCompat.getCurrentWebViewPackage(this)?.versionName ?: "tidak diketahui"
        AlertDialog.Builder(this)
            .setTitle("Tentang MuseRoom")
            .setMessage(
                "Satu akun satu ruangan: sesi login, proxy, dan kuota tiap akun terpisah. " +
                    "Login sekali per akun; chat terakhir dipulihkan saat akun dibuka lagi.\n\n" +
                    "Status Bangun artinya proses akun sedang hidup di HP. Tidur artinya " +
                    "prosesnya berhenti menghemat memori, sesinya tetap tersimpan dan " +
                    "membuka akun membangunkannya tanpa login ulang. Tidak ada batas " +
                    "angka akun bangun; HP yang menentukan lewat tekanan memori.\n\n" +
                    "Angka sisa resmi berasal langsung dari Webshare dan mencakup " +
                    "pemakaian di luar MuseRoom. Pemakaian lokal adalah hitungan " +
                    "MuseRoom di HP ini per akun.\n\n" +
                    "WebView HP: $webViewVersion · proxy per proses: " +
                    (if (WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) "didukung" else "tidak didukung")
            )
            .setPositiveButton("Tutup", null)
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
     * selalu ada, lalu proxy dari kelompok Webshare. Dipakai saat tambah
     * akun (isNew, akun baru disimpan sesudah pilihan) dan ganti proxy.
     */
    private fun pickRoute(data: Store.Data, account: Account, isNew: Boolean = false) {
        fun finish() {
            if (isNew && data.accounts.none { it.id == account.id }) data.accounts += account
            Store.save(this, data)
            render()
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
        if (isNew) labels += "Belum dikunci (atur nanti)"
        AlertDialog.Builder(this)
            .setTitle("Jalur jaringan untuk ${account.name}")
            .setItems(labels.toTypedArray()) { _, which ->
                when {
                    which == 0 -> {
                        account.proxyId = ""
                        account.noProxy = true
                        finish()
                    }
                    isNew && which == labels.lastIndex -> finish()
                    else -> {
                        val chosen = data.proxies[which - 1]
                        val holder = data.accounts.firstOrNull {
                            it.proxyId == chosen.id && it.id != account.id
                        }
                        if (holder == null) {
                            account.proxyId = chosen.id
                            account.noProxy = false
                            finish()
                        } else {
                            // Tidak ada timpa diam-diam.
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
            }
            .setNegativeButton("Batal", null)
            .show()
    }

    private fun addGroup(data: Store.Data) {
        inputDialog("Nama kelompok", "mis. pejuang cuan") { name ->
            if (name.isBlank()) return@inputDialog
            if (data.groups.any { it.name.equals(name, true) }) {
                Toast.makeText(this, "Nama kelompok sudah dipakai", Toast.LENGTH_LONG).show()
                return@inputDialog
            }
            inputDialog("API key Webshare", "Tempel API key, tidak ditampilkan lagi", password = true) { key ->
                if (key.isBlank()) return@inputDialog
                val hash = Store.sha256Hex(key)
                data.groups.firstOrNull { it.apiKeyHash == hash }?.let {
                    Toast.makeText(this, "API key ini sudah jadi kelompok ${it.name}", Toast.LENGTH_LONG).show()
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
                            toast("Kelompok $name jadi: ${fetched.proxies.size} proxy, sisa ${fmtBytes(group.remainingBytes())}")
                            render()
                        }
                    } catch (e: Exception) {
                        runOnUiThread {
                            errorDialog(
                                "Gagal tambah kelompok",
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
            toast("Kelompok ${group.name} perlu API key ulang")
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
        inputDialog("Ganti nama kelompok", "Nama kelompok", initial = group.name) { name ->
            if (name.isBlank()) return@inputDialog
            if (data.groups.any { it.id != group.id && it.name.equals(name, true) }) {
                toast("Nama kelompok sudah dipakai")
                return@inputDialog
            }
            group.name = name
            Store.save(this, data)
            render()
        }
    }

    private fun deleteGroup(data: Store.Data, group: QuotaGroup) {
        AlertDialog.Builder(this)
            .setTitle("Hapus kelompok ${group.name}?")
            .setMessage("Proxy kelompok ini dilepas dari akun yang memakainya. Akun dan sesinya tetap.")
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
}
