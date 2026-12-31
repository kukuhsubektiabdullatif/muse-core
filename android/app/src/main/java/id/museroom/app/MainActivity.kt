package id.museroom.app

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.text.InputType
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
 * Beranda MuseRoom Android: akun dan kelompok kuota, sama desktop.
 * Tambah API key Webshare memunculkan 10 proxy otomatis; tambah lagi,
 * kelompok baru lagi. Meter resmi dari Webshare, pemakaian lokal per Muse
 * di bawahnya. Tanpa batas angka akun bangun.
 */
class MainActivity : Activity() {

    private val io = Executors.newSingleThreadExecutor()
    private lateinit var container: LinearLayout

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

    private fun render() {
        val data = Store.load(this)
        // Gabungkan pemakaian lokal terbaru dari proses slot.
        data.accounts.forEach { a ->
            Store.readUsage(this, a.id)?.let { (cycle, todayBytes, day) ->
                a.localCycleBytes = cycle
                a.localTodayBytes = todayBytes
                a.localDay = day
            }
        }
        container.removeAllViews()

        container.addView(title(this, "MuseRoom", 26f))
        container.addView(body(this, "Satu akun satu ruangan, proxy dan kuotanya sendiri.", muted = true))
        container.addView(spacer(this, 16))

        // --- Akun ---
        container.addView(title(this, "Akun", 18f))
        container.addView(spacer(this, 8))
        if (data.accounts.isEmpty()) {
            val c = card(this)
            c.addView(body(this, "Belum ada akun. Tambah akun pertama, lalu kunci satu proxy ke akun itu.", muted = true))
            container.addView(c)
        }
        data.accounts.forEach { account ->
            val proxy = data.proxies.firstOrNull { it.id == account.proxyId }
            val group = data.groups.firstOrNull { it.id == proxy?.groupId }
            val c = card(this)
            c.addView(title(this, account.name, 17f))
            c.addView(body(
                this,
                when {
                    proxy == null -> "belum dikunci ke proxy"
                    group != null -> "${group.name} · ${proxy.label()}"
                    else -> proxy.label()
                },
                muted = true, size = 13f
            ))
            c.addView(body(
                this,
                "pemakaian lokal: hari ini ${fmtBytes(account.localTodayBytes)} · siklus ${fmtBytes(account.localCycleBytes)}",
                muted = true, size = 13f
            ))
            c.addView(spacer(this, 10))
            val r = row(this)
            r.addView(accentButton(this, "Buka chat") { openAccount(account) }.apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            r.addView(ghostButton(this, "Ganti proxy") { pickProxy(data, account) }.apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { leftMargin = dp(8) }
            })
            c.addView(r)
            container.addView(c)
        }
        container.addView(ghostButton(this, "+ Tambah akun") { addAccount(data) })
        container.addView(spacer(this, 20))

        // --- Kelompok kuota ---
        container.addView(title(this, "Kelompok kuota", 18f))
        container.addView(spacer(this, 8))
        if (data.groups.isEmpty()) {
            val c = card(this)
            c.addView(body(
                this,
                "Belum ada kelompok. Tambah API key Webshare, 10 proxy-nya muncul otomatis " +
                    "beserta meteran resminya.",
                muted = true
            ))
            container.addView(c)
        }
        data.groups.forEach { group ->
            val proxies = data.proxies.filter { it.groupId == group.id }
            val c = card(this)
            val head = row(this)
            head.addView(title(this, group.name, 17f).apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            head.addView(title(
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
            c.addView(head)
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
            c.addView(body(
                this,
                "${proxies.size} proxy · pemakaian lokal Muse siklus ini ${fmtBytes(localTotal)}",
                muted = true, size = 13f
            ))
            if (group.needsKey) {
                c.addView(body(this, "perlu API key ulang", size = 13f).apply {
                    setTextColor(Palette.DANGER)
                })
            } else if (group.lastError.isNotBlank()) {
                c.addView(body(this, group.lastError, muted = true, size = 12f))
            }
            c.addView(spacer(this, 10))
            proxies.forEach { p ->
                val holder = data.accounts.firstOrNull { it.proxyId == p.id }
                c.addView(body(
                    this,
                    "${p.label()}  ·  " + (holder?.name ?: "bebas") + if (p.stale) "  ·  diganti" else "",
                    muted = holder == null, size = 13f
                ))
            }
            c.addView(spacer(this, 10))
            val r = row(this)
            r.addView(ghostButton(this, "Refresh") { refreshGroup(data, group) }.apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            })
            r.addView(ghostButton(this, "Ganti nama") { renameGroup(data, group) }.apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { leftMargin = dp(8) }
            })
            r.addView(ghostButton(this, "Hapus") { deleteGroup(data, group) }.apply {
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { leftMargin = dp(8) }
            })
            c.addView(r)
            container.addView(c)
        }
        container.addView(accentButton(this, "+ Tambah kelompok Webshare") { addGroup(data) })
        container.addView(spacer(this, 20))

        // --- Uji bukti ---
        val proof = card(this)
        proof.addView(title(this, "Uji bukti tahap 1", 16f))
        val webViewVersion = WebViewCompat.getCurrentWebViewPackage(this)?.versionName ?: "tidak diketahui"
        proof.addView(body(
            this,
            "WebView HP: $webViewVersion\n" +
                "Proxy override per proses: " +
                (if (WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE)) "didukung" else "tidak didukung") +
                "\nBuktikan: kunci dua akun ke dua proxy berbeda, buka keduanya, " +
                "IP keluar di kepala chat harus berbeda dan sesuai proxy masing-masing. " +
                "Login akun cadangan di satu akun tidak boleh muncul di akun lain.",
            muted = true, size = 13f
        ))
        container.addView(proof)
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
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        })
    }

    private fun inputDialog(
        titleText: String, hint: String, password: Boolean = false, onOk: (String) -> Unit
    ) {
        val input = EditText(this).apply {
            this.hint = hint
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
            data.accounts += Account(id = Store.newId("akun"), name = name, slot = slot)
            Store.save(this, data)
            render()
        }
    }

    private fun pickProxy(data: Store.Data, account: Account) {
        if (data.proxies.isEmpty()) {
            Toast.makeText(this, "Tambah kelompok Webshare dulu", Toast.LENGTH_LONG).show()
            return
        }
        val labels = data.proxies.map { p ->
            val group = data.groups.firstOrNull { it.id == p.groupId }
            val holder = data.accounts.firstOrNull { it.proxyId == p.id && it.id != account.id }
            "${group?.name ?: "-"} · ${p.label()}" +
                when {
                    p.id == account.proxyId -> " · dipakai akun ini"
                    holder != null -> " · dipakai ${holder.name}"
                    else -> " · bebas"
                }
        }.toTypedArray()
        AlertDialog.Builder(this)
            .setTitle("Kunci proxy untuk ${account.name}")
            .setItems(labels) { _, which ->
                val chosen = data.proxies[which]
                val holder = data.accounts.firstOrNull { it.proxyId == chosen.id && it.id != account.id }
                if (holder == null) {
                    account.proxyId = chosen.id
                    Store.save(this, data)
                    render()
                } else {
                    // Tidak ada timpa diam-diam.
                    AlertDialog.Builder(this)
                        .setTitle("Proxy dipakai ${holder.name}")
                        .setMessage("Pakai bersama, atau timpa supaya ${holder.name} kehilangan proxy ini?")
                        .setPositiveButton("Pakai bersama") { _, _ ->
                            account.proxyId = chosen.id
                            Store.save(this, data)
                            render()
                        }
                        .setNegativeButton("Timpa") { _, _ ->
                            holder.proxyId = ""
                            account.proxyId = chosen.id
                            Store.save(this, data)
                            render()
                        }
                        .setNeutralButton("Batal", null)
                        .show()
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
        inputDialog("Ganti nama kelompok", group.name) { name ->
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
                data.accounts.forEach { if (it.proxyId in removedIds) it.proxyId = "" }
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
