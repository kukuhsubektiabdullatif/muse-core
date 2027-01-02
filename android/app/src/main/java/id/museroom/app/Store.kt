package id.museroom.app

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/** Satu proxy dari satu kelompok Webshare. Password terenkripsi Keystore. */
data class ProxyEntry(
    val id: String,
    val groupId: String,
    val host: String,
    val port: Int,
    val username: String,
    val sealedPassword: String,
    val stale: Boolean = false,
) {
    fun label(): String = "$host:$port"
    fun canonicalKey(): String = "http://$username@$host:$port"
}

/** Satu kelompok = satu akun Webshare = satu API key = satu jatah kuota. */
data class QuotaGroup(
    val id: String,
    var name: String,
    val sealedKey: String,
    val apiKeyHash: String,
    var usedBytes: Long = 0,
    var quotaBytes: Long = 0,
    var projected: Boolean = false,
    var periodStart: String = "",
    var periodEnd: String = "",
    var updatedAtUnix: Long = 0,
    var officialOk: Boolean = false,
    var lastError: String = "",
    var needsKey: Boolean = false,
) {
    fun remainingBytes(): Long = (quotaBytes - usedBytes).coerceAtLeast(0)
    fun percent(): Int =
        if (quotaBytes > 0) ((usedBytes * 100) / quotaBytes).toInt().coerceIn(0, 999) else 0
}

/** Satu profil VPN WireGuard dari berkas .conf impor. Isi .conf utuh
 *  (termasuk kunci privat) tersimpan terenkripsi Keystore, tidak pernah
 *  ditampilkan lagi; yang tampil hanya nama dan endpoint. */
data class VpnProfile(
    val id: String,
    var name: String,
    val sealedConf: String,
    val endpoint: String = "",
)

/** Satu akun Muse = satu slot proses Android. */
data class Account(
    val id: String,
    var name: String,
    val slot: Int,
    var proxyId: String = "",
    /** Pilihan sadar: tanpa proxy, ikut jaringan/VPN HP. Beda dari belum dikunci. */
    var noProxy: Boolean = false,
    /** Profil VPN terpilih; non-kosong berarti jalur VPN (menang atas proxy). */
    var vpnId: String = "",
    /** Centang "Jangan tidurkan otomatis" untuk akun utama. */
    var keepAwake: Boolean = false,
    /** Zona waktu & bahasa akun: "auto" ikut negara jalur (bawaan),
     *  "hp" ikut HP, "manual" preset pilihan Kukuh. */
    var localeMode: String = "auto",
    var localePreset: String = "",
    var localCycleBytes: Long = 0,
    var localTodayBytes: Long = 0,
    var localDay: String = "",
)

/** Preset zona waktu + bahasa per negara jalur. Geolokasi tidak pernah
 *  diaktifkan (kebocoran lokasi asli); hanya sinyal zona/bahasa ini. */
data class LocalePreset(val code: String, val label: String, val timeZone: String, val language: String)

object LocaleProfile {
    val presets = listOf(
        LocalePreset("JP", "Jepang · Tokyo · 日本語", "Asia/Tokyo", "ja-JP"),
        LocalePreset("ID", "Indonesia · Jakarta · Indonesia", "Asia/Jakarta", "id-ID"),
        LocalePreset("SG", "Singapura · English", "Asia/Singapore", "en-SG"),
        LocalePreset("US", "Amerika · New York · English", "America/New_York", "en-US"),
        LocalePreset("GB", "Inggris · London · English", "Europe/London", "en-GB"),
        LocalePreset("NL", "Belanda · Amsterdam · Nederlands", "Europe/Amsterdam", "nl-NL"),
        LocalePreset("DE", "Jerman · Berlin · Deutsch", "Europe/Berlin", "de-DE"),
        LocalePreset("FR", "Prancis · Paris · Français", "Europe/Paris", "fr-FR"),
        LocalePreset("KR", "Korea · Seoul · 한국어", "Asia/Seoul", "ko-KR"),
        LocalePreset("AU", "Australia · Sydney · English", "Australia/Sydney", "en-AU"),
        LocalePreset("MY", "Malaysia · Kuala Lumpur · Melayu", "Asia/Kuala_Lumpur", "ms-MY"),
        LocalePreset("TH", "Thailand · Bangkok · ไทย", "Asia/Bangkok", "th-TH"),
        LocalePreset("VN", "Vietnam · Ho Chi Minh · Tiếng Việt", "Asia/Ho_Chi_Minh", "vi-VN"),
        LocalePreset("PH", "Filipina · Manila · English", "Asia/Manila", "en-PH"),
        LocalePreset("IN", "India · Kolkata · English", "Asia/Kolkata", "en-IN"),
        LocalePreset("CA", "Kanada · Toronto · English", "America/Toronto", "en-CA"),
        LocalePreset("CH", "Swiss · Zurich · Deutsch", "Europe/Zurich", "de-CH"),
        LocalePreset("SE", "Swedia · Stockholm · Svenska", "Europe/Stockholm", "sv-SE"),
        LocalePreset("ES", "Spanyol · Madrid · Español", "Europe/Madrid", "es-ES"),
        LocalePreset("IT", "Italia · Roma · Italiano", "Europe/Rome", "it-IT"),
        LocalePreset("BR", "Brasil · Sao Paulo · Português", "America/Sao_Paulo", "pt-BR"),
        LocalePreset("MX", "Meksiko · Mexico City · Español", "America/Mexico_City", "es-MX"),
        LocalePreset("AE", "UEA · Dubai · العربية", "Asia/Dubai", "ar-AE"),
        LocalePreset("TR", "Turki · Istanbul · Türkçe", "Europe/Istanbul", "tr-TR"),
        LocalePreset("PL", "Polandia · Warsawa · Polski", "Europe/Warsaw", "pl-PL"),
        LocalePreset("FI", "Finlandia · Helsinki · Suomi", "Europe/Helsinki", "fi-FI"),
        LocalePreset("NO", "Norwegia · Oslo · Norsk", "Europe/Oslo", "nb-NO"),
        LocalePreset("DK", "Denmark · Kopenhagen · Dansk", "Europe/Copenhagen", "da-DK"),
        LocalePreset("IE", "Irlandia · Dublin · English", "Europe/Dublin", "en-IE"),
        LocalePreset("NZ", "Selandia Baru · Auckland · English", "Pacific/Auckland", "en-NZ"),
        LocalePreset("HK", "Hong Kong · 中文", "Asia/Hong_Kong", "zh-HK"),
        LocalePreset("TW", "Taiwan · Taipei · 中文", "Asia/Taipei", "zh-TW"),
    )
    fun byCode(code: String): LocalePreset? =
        presets.firstOrNull { it.code.equals(code, ignoreCase = true) }

    /** Preset efektif akun: null = ikut HP apa adanya. Auto tanpa negara
     *  terdeteksi juga null (belum diketahui, jangan mengarang). */
    fun effective(account: Account?, exitCountry: String): LocalePreset? = when (account?.localeMode) {
        "hp" -> null
        "manual" -> byCode(account.localePreset)
        else -> byCode(exitCountry)
    }

    fun shortLabel(account: Account?, exitCountry: String): String {
        val p = effective(account, exitCountry)
        return when {
            p != null -> p.timeZone.substringAfterLast('/') + " · " + p.language
            account?.localeMode == "hp" -> "ikut HP"
            account?.localeMode == "manual" -> "manual"
            else -> "zona otomatis…"
        }
    }
}

/**
 * Penyimpanan file JSON di filesDir. Proses utama menulis; proses slot
 * membaca dan menulis berkas pemakaian lokalnya sendiri, jadi tidak ada
 * perebutan tulis antarproses pada berkas yang sama.
 */
object Store {
    private fun file(ctx: Context) = File(ctx.filesDir, "museroom-data.json")

    data class Data(
        val groups: MutableList<QuotaGroup> = mutableListOf(),
        val proxies: MutableList<ProxyEntry> = mutableListOf(),
        val accounts: MutableList<Account> = mutableListOf(),
        val vpns: MutableList<VpnProfile> = mutableListOf(),
    )

    @Synchronized
    fun load(ctx: Context): Data {
        val f = file(ctx)
        if (!f.exists()) return Data()
        return try {
            val root = JSONObject(f.readText())
            val data = Data()
            root.optJSONArray("groups")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    data.groups += QuotaGroup(
                        id = o.getString("id"),
                        name = o.optString("name"),
                        sealedKey = o.optString("sealedKey"),
                        apiKeyHash = o.optString("apiKeyHash"),
                        usedBytes = o.optLong("usedBytes"),
                        quotaBytes = o.optLong("quotaBytes"),
                        projected = o.optBoolean("projected"),
                        periodStart = o.optString("periodStart"),
                        periodEnd = o.optString("periodEnd"),
                        updatedAtUnix = o.optLong("updatedAtUnix"),
                        officialOk = o.optBoolean("officialOk"),
                        lastError = o.optString("lastError"),
                        needsKey = o.optBoolean("needsKey"),
                    )
                }
            }
            root.optJSONArray("proxies")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    data.proxies += ProxyEntry(
                        id = o.getString("id"),
                        groupId = o.optString("groupId"),
                        host = o.optString("host"),
                        port = o.optInt("port"),
                        username = o.optString("username"),
                        sealedPassword = o.optString("sealedPassword"),
                        stale = o.optBoolean("stale"),
                    )
                }
            }
            root.optJSONArray("accounts")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    data.accounts += Account(
                        id = o.getString("id"),
                        name = o.optString("name"),
                        slot = o.optInt("slot"),
                        proxyId = o.optString("proxyId"),
                        noProxy = o.optBoolean("noProxy"),
                        vpnId = o.optString("vpnId"),
                        keepAwake = o.optBoolean("keepAwake"),
                        localeMode = o.optString("localeMode", "auto"),
                        localePreset = o.optString("localePreset"),
                        localCycleBytes = o.optLong("localCycleBytes"),
                        localTodayBytes = o.optLong("localTodayBytes"),
                        localDay = o.optString("localDay"),
                    )
                }
            }
            root.optJSONArray("vpns")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    data.vpns += VpnProfile(
                        id = o.getString("id"),
                        name = o.optString("name"),
                        sealedConf = o.optString("sealedConf"),
                        endpoint = o.optString("endpoint"),
                    )
                }
            }
            data
        } catch (e: Exception) {
            Data()
        }
    }

    @Synchronized
    fun save(ctx: Context, data: Data) {
        val root = JSONObject()
        root.put("groups", JSONArray().apply {
            data.groups.forEach { g ->
                put(JSONObject().apply {
                    put("id", g.id); put("name", g.name)
                    put("sealedKey", g.sealedKey); put("apiKeyHash", g.apiKeyHash)
                    put("usedBytes", g.usedBytes); put("quotaBytes", g.quotaBytes)
                    put("projected", g.projected)
                    put("periodStart", g.periodStart); put("periodEnd", g.periodEnd)
                    put("updatedAtUnix", g.updatedAtUnix)
                    put("officialOk", g.officialOk); put("lastError", g.lastError)
                    put("needsKey", g.needsKey)
                })
            }
        })
        root.put("proxies", JSONArray().apply {
            data.proxies.forEach { p ->
                put(JSONObject().apply {
                    put("id", p.id); put("groupId", p.groupId)
                    put("host", p.host); put("port", p.port)
                    put("username", p.username)
                    put("sealedPassword", p.sealedPassword); put("stale", p.stale)
                })
            }
        })
        root.put("accounts", JSONArray().apply {
            data.accounts.forEach { a ->
                put(JSONObject().apply {
                    put("id", a.id); put("name", a.name); put("slot", a.slot)
                    put("proxyId", a.proxyId)
                    put("noProxy", a.noProxy)
                    put("vpnId", a.vpnId)
                    put("keepAwake", a.keepAwake)
                    put("localeMode", a.localeMode)
                    put("localePreset", a.localePreset)
                    put("localCycleBytes", a.localCycleBytes)
                    put("localTodayBytes", a.localTodayBytes)
                    put("localDay", a.localDay)
                })
            }
        })
        root.put("vpns", JSONArray().apply {
            data.vpns.forEach { v ->
                put(JSONObject().apply {
                    put("id", v.id); put("name", v.name)
                    put("sealedConf", v.sealedConf); put("endpoint", v.endpoint)
                })
            }
        })
        val tmp = File(ctx.filesDir, "museroom-data.json.tmp")
        tmp.writeText(root.toString())
        tmp.renameTo(file(ctx))
    }

    /** Pemakaian lokal per akun ditulis proses slot ke berkasnya sendiri. */
    fun writeUsage(ctx: Context, accountId: String, cycleBytes: Long, todayBytes: Long, day: String) {
        try {
            File(ctx.filesDir, "usage-$accountId.json").writeText(
                JSONObject().apply {
                    put("cycleBytes", cycleBytes)
                    put("todayBytes", todayBytes)
                    put("day", day)
                }.toString()
            )
        } catch (e: Exception) {
            // Hitungan lokal gagal ditulis bukan alasan crash.
        }
    }

    fun readUsage(ctx: Context, accountId: String): Triple<Long, Long, String>? = try {
        val f = File(ctx.filesDir, "usage-$accountId.json")
        if (!f.exists()) null else {
            val o = JSONObject(f.readText())
            Triple(o.optLong("cycleBytes"), o.optLong("todayBytes"), o.optString("day"))
        }
    } catch (e: Exception) {
        null
    }

    /** Keadaan terakhir akun: URL chat, IP keluar, waktu dibuka. Ditulis proses slot. */
    data class AccountState(
        val lastUrl: String = "",
        val exitIp: String = "",
        val lastOpenedUnix: Long = 0,
        val awake: Boolean = false,
        /** Status hidup Muse sebenarnya: "", "working", "approval". */
        val liveKind: String = "",
        val liveStatus: String = "",
        /** Kapan proses akun ini bangun (untuk tenggang auto tidur). */
        val awakeSinceUnix: Long = 0,
        /** Port forwarder lokal akun bangun (0 = tidak ada), untuk tes
         *  kecepatan langsung dari beranda tanpa broadcast antarproses. */
        val forwarderPort: Int = 0,
        /** Kode negara IP keluar terakhir (JP/US/...), untuk zona &
         *  bahasa otomatis mengikuti negara jalur. */
        val exitCountry: String = "",
    )

    fun writeState(ctx: Context, accountId: String, state: AccountState) {
        try {
            File(ctx.filesDir, "state-$accountId.json").writeText(
                JSONObject().apply {
                    put("lastUrl", state.lastUrl)
                    put("exitIp", state.exitIp)
                    put("lastOpenedUnix", state.lastOpenedUnix)
                    put("awake", state.awake)
                    put("liveKind", state.liveKind)
                    put("liveStatus", state.liveStatus)
                    put("awakeSinceUnix", state.awakeSinceUnix)
                    put("forwarderPort", state.forwarderPort)
                    put("exitCountry", state.exitCountry)
                }.toString()
            )
        } catch (e: Exception) {
        }
    }

    fun readState(ctx: Context, accountId: String): AccountState = try {
        val f = File(ctx.filesDir, "state-$accountId.json")
        if (!f.exists()) AccountState() else {
            val o = JSONObject(f.readText())
            AccountState(
                lastUrl = o.optString("lastUrl"),
                exitIp = o.optString("exitIp"),
                lastOpenedUnix = o.optLong("lastOpenedUnix"),
                awake = o.optBoolean("awake"),
                liveKind = o.optString("liveKind"),
                liveStatus = o.optString("liveStatus"),
                awakeSinceUnix = o.optLong("awakeSinceUnix"),
                forwarderPort = o.optInt("forwarderPort"),
            )
        }
    } catch (e: Exception) {
        AccountState()
    }

    /** Pemilik sesi terakhir per slot, supaya slot bekas akun lain dibersihkan dulu. */
    fun readSlotOwner(ctx: Context, slot: Int): String = try {
        File(ctx.filesDir, "slot-owner-$slot.txt").readText().trim()
    } catch (e: Exception) { "" }

    fun writeSlotOwner(ctx: Context, slot: Int, accountId: String) {
        try { File(ctx.filesDir, "slot-owner-$slot.txt").writeText(accountId) } catch (e: Exception) { }
    }

    /** Hasil tes kecepatan terakhir per akun (ditulis proses yang mengetes). */
    fun writeSpeed(ctx: Context, accountId: String, result: SpeedTest.Result) {
        try {
            File(ctx.filesDir, "speed-$accountId.json").writeText(result.toJson())
        } catch (e: Exception) { }
    }

    fun readSpeed(ctx: Context, accountId: String): SpeedTest.Result? = try {
        val f = File(ctx.filesDir, "speed-$accountId.json")
        if (!f.exists()) null else SpeedTest.Result.fromJson(f.readText())
    } catch (e: Exception) { null }

    /** Frame terakhir chat akun (placeholder saat pindah akun). */
    fun frameFile(ctx: Context, accountId: String) =
        File(ctx.filesDir, "frame-$accountId.jpg")

    /** Dua akun terakhir dibuka: dilindungi keep-alive ringan. */
    fun recentAccountIds(ctx: Context, data: Data): Set<String> =
        data.accounts.sortedByDescending { readState(ctx, it.id).lastOpenedUnix }
            .take(2).map { it.id }.toSet()

    fun deleteAccountFiles(ctx: Context, accountId: String) {
        frameFile(ctx, accountId).delete()
        File(ctx.filesDir, "usage-$accountId.json").delete()
        File(ctx.filesDir, "state-$accountId.json").delete()
        File(ctx.filesDir, "speed-$accountId.json").delete()
        Avatar.delete(ctx, accountId)
    }

    /** Ruangan terakhir yang dilihat: id akun, atau "dashboard" bila Kukuh
     *  sendiri kembali ke beranda. Ikon launcher meneruskan ke sini. */
    fun writeLastRoom(ctx: Context, room: String) {
        try { File(ctx.filesDir, "last-room.txt").writeText(room) } catch (e: Exception) { }
    }

    fun readLastRoom(ctx: Context): String = try {
        File(ctx.filesDir, "last-room.txt").readText().trim()
    } catch (e: Exception) { "" }

    // --- Pengaturan auto tidur (prefs "ui") ---
    fun autoSleepOn(ctx: Context): Boolean =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).getBoolean("autoSleep", true)
    fun autoSleepMax(ctx: Context): Int =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).getInt("autoSleepMax", 3).coerceIn(2, 5)
    fun autoSleepGraceMin(ctx: Context): Int =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).getInt("autoSleepGrace", 10)
    fun setAutoSleep(ctx: Context, on: Boolean? = null, max: Int? = null, grace: Int? = null) {
        val e = ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).edit()
        if (on != null) e.putBoolean("autoSleep", on)
        if (max != null) e.putInt("autoSleepMax", max.coerceIn(2, 5))
        if (grace != null) e.putInt("autoSleepGrace", grace)
        e.apply()
    }

    // --- Notifikasi selesai kerja (prefs "ui", bawaan nyala) ---
    fun doneNotifOn(ctx: Context): Boolean =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).getBoolean("doneNotif", true)
    fun setDoneNotif(ctx: Context, on: Boolean) {
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).edit()
            .putBoolean("doneNotif", on).apply()
    }

    // --- Mode Jalan di latar (prefs "ui", bawaan nyala) ---
    fun backgroundOn(ctx: Context): Boolean =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE)
            .getBoolean("background", true)
    fun setBackground(ctx: Context, on: Boolean) {
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).edit()
            .putBoolean("background", on).apply()
    }

    fun sha256Hex(text: String): String =
        MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
            .joinToString("") { "%02x".format(it) }

    fun newId(prefix: String): String =
        prefix + "-" + java.util.UUID.randomUUID().toString().take(8)
}
