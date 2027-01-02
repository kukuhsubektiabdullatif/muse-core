package id.museroom.app

import android.content.Context
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

/**
 * Cadangan terenkripsi MuseRoom (.mrbak) untuk pindah HP / install ulang.
 *
 * Rahasia di HP tersegel kunci Android Keystore yang tidak bisa diekspor,
 * jadi cadangan memakai kata sandi buatan Kukuh: kunci diturunkan
 * PBKDF2-HMAC-SHA256 (salt acak), isi dienkripsi AES-256-GCM (IV acak).
 * Rahasia dibuka dari Keystore hanya di memori saat ekspor dan langsung
 * masuk enkripsi kata sandi; tidak pernah ditulis polos ke berkas/log.
 * Sesi login Muse tidak ikut cadangan; sesudah impor login tiap akun
 * sekali lagi. Tanpa kata sandi berkas tidak bisa dibuka siapa pun.
 */
object Backup {
    private const val MAGIC = "MUSEROOM-BACKUP"
    private const val FORMAT = 1
    private const val ITERATIONS = 210_000

    class BackupException(message: String) : Exception(message)

    /** Isi cadangan yang sudah terbuka dan tervalidasi, siap pratinjau. */
    class Payload(
        val createdAt: String,
        val groups: List<GroupIn>,
        val proxies: List<ProxyIn>,
        val vpns: List<VpnIn>,
        val accounts: List<AccountIn>,
        val settings: JSONObject,
    )

    data class GroupIn(
        val id: String, val name: String, val apiKey: String,
        val usedBytes: Long, val quotaBytes: Long, val projected: Boolean,
        val periodStart: String, val periodEnd: String,
        val updatedAtUnix: Long, val officialOk: Boolean,
    )

    data class ProxyIn(
        val id: String, val groupId: String, val host: String,
        val port: Int, val username: String, val password: String,
        val stale: Boolean,
    )

    data class VpnIn(
        val id: String, val name: String, val conf: String, val endpoint: String,
    )

    data class AccountIn(
        val id: String, val name: String, val slot: Int,
        val proxyId: String, val noProxy: Boolean, val vpnId: String,
        val keepAwake: Boolean, val localeMode: String, val localePreset: String,
        val avatarManual: Boolean, val avatarPngB64: String,
    )

    data class ImportResult(
        val accountsAdded: Int, val accountsSkipped: Int,
        val groupsAdded: Int, val vpnsAdded: Int,
    )

    private fun deriveKey(password: CharArray, salt: ByteArray, iterations: Int): SecretKeySpec {
        val spec = PBEKeySpec(password, salt, iterations, 256)
        try {
            val bytes = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
                .generateSecret(spec).encoded
            return SecretKeySpec(bytes, "AES")
        } finally {
            spec.clearPassword()
        }
    }

    private fun unsealOrThrow(sealed: String, what: String): String {
        if (sealed.isBlank()) return ""
        return Crypto.unseal(sealed)
            ?: throw BackupException(
                "$what tidak terbaca dari kunci HP ini, jadi cadangan dibatalkan " +
                    "supaya tidak ada rahasia yang hilang diam-diam. " +
                    "Isi ulang $what itu dulu, lalu ekspor lagi."
            )
    }

    /** Bangun berkas cadangan terenkripsi dari data sekarang. */
    fun export(ctx: Context, password: CharArray): ByteArray {
        val data = Store.load(ctx)
        val prefs = ctx.getSharedPreferences("ui", Context.MODE_PRIVATE)
        val root = JSONObject()
        root.put("format", FORMAT)
        root.put(
            "createdAt",
            java.text.SimpleDateFormat("yyyy-MM-dd HH:mm", java.util.Locale.US)
                .format(java.util.Date())
        )
        root.put("settings", JSONObject().apply {
            put("theme", Palette.mode(ctx))
            put("autoSleep", Store.autoSleepOn(ctx))
            put("autoSleepMax", Store.autoSleepMax(ctx))
            put("autoSleepGrace", Store.autoSleepGraceMin(ctx))
            put("doneNotif", Store.doneNotifOn(ctx))
            put("background", Store.backgroundOn(ctx))
        })
        root.put("groups", JSONArray().apply {
            data.groups.forEach { g ->
                put(JSONObject().apply {
                    put("id", g.id); put("name", g.name)
                    put("apiKey", unsealOrThrow(g.sealedKey, "API key proxy ${g.name}"))
                    put("usedBytes", g.usedBytes); put("quotaBytes", g.quotaBytes)
                    put("projected", g.projected)
                    put("periodStart", g.periodStart); put("periodEnd", g.periodEnd)
                    put("updatedAtUnix", g.updatedAtUnix); put("officialOk", g.officialOk)
                })
            }
        })
        root.put("proxies", JSONArray().apply {
            data.proxies.forEach { p ->
                put(JSONObject().apply {
                    put("id", p.id); put("groupId", p.groupId)
                    put("host", p.host); put("port", p.port)
                    put("username", p.username)
                    put("password", unsealOrThrow(p.sealedPassword, "kata sandi proxy ${p.label()}"))
                    put("stale", p.stale)
                })
            }
        })
        root.put("vpns", JSONArray().apply {
            data.vpns.forEach { v ->
                put(JSONObject().apply {
                    put("id", v.id); put("name", v.name)
                    put("conf", unsealOrThrow(v.sealedConf, "konfigurasi VPN ${v.name}"))
                    put("endpoint", v.endpoint)
                })
            }
        })
        root.put("accounts", JSONArray().apply {
            data.accounts.forEach { a ->
                val manual = prefs.getBoolean("avatar-manual-${a.id}", false)
                val avatarB64 = if (manual) {
                    val f = File(ctx.filesDir, "avatar-${a.id}.png")
                    if (f.exists() && f.length() in 1..2_000_000) {
                        Base64.encodeToString(f.readBytes(), Base64.NO_WRAP)
                    } else ""
                } else ""
                put(JSONObject().apply {
                    put("id", a.id); put("name", a.name); put("slot", a.slot)
                    put("proxyId", a.proxyId); put("noProxy", a.noProxy)
                    put("vpnId", a.vpnId); put("keepAwake", a.keepAwake)
                    put("localeMode", a.localeMode); put("localePreset", a.localePreset)
                    put("avatarManual", manual && avatarB64.isNotBlank())
                    put("avatarPngB64", avatarB64)
                })
            }
        })

        val random = SecureRandom()
        val salt = ByteArray(16).also { random.nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, deriveKey(password, salt, ITERATIONS))
        val envelope = JSONObject().apply {
            put("magic", MAGIC)
            put("format", FORMAT)
            put("kdf", "PBKDF2-HMAC-SHA256")
            put("iterations", ITERATIONS)
            put("salt", Base64.encodeToString(salt, Base64.NO_WRAP))
            put("iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP))
            put(
                "ciphertext",
                Base64.encodeToString(
                    cipher.doFinal(root.toString().toByteArray(Charsets.UTF_8)),
                    Base64.NO_WRAP
                )
            )
        }
        return envelope.toString().toByteArray(Charsets.UTF_8)
    }

    /** Buka berkas cadangan; kata sandi salah/berkas rusak = exception
     *  jelas, data lama tidak disentuh sama sekali di tahap ini. */
    fun decrypt(bytes: ByteArray, password: CharArray): Payload {
        if (bytes.size > 10_000_000) {
            throw BackupException("Berkas terlalu besar, bukan cadangan MuseRoom.")
        }
        val envelope = try {
            JSONObject(String(bytes, Charsets.UTF_8))
        } catch (e: Exception) {
            throw BackupException("Berkas ini bukan cadangan MuseRoom (.mrbak).")
        }
        if (envelope.optString("magic") != MAGIC) {
            throw BackupException("Berkas ini bukan cadangan MuseRoom (.mrbak).")
        }
        val format = envelope.optInt("format", 0)
        if (format < 1 || format > FORMAT) {
            throw BackupException(
                "Format cadangan versi $format belum dikenal aplikasi ini. " +
                    "Perbarui MuseRoom dulu, lalu impor lagi."
            )
        }
        val iterations = envelope.optInt("iterations", 0)
        if (iterations < 50_000 || iterations > 2_000_000) {
            throw BackupException("Berkas cadangan rusak (parameter enkripsi tidak wajar).")
        }
        val plain = try {
            val salt = Base64.decode(envelope.getString("salt"), Base64.NO_WRAP)
            val iv = Base64.decode(envelope.getString("iv"), Base64.NO_WRAP)
            val body = Base64.decode(envelope.getString("ciphertext"), Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(
                Cipher.DECRYPT_MODE,
                deriveKey(password, salt, iterations),
                GCMParameterSpec(128, iv)
            )
            String(cipher.doFinal(body), Charsets.UTF_8)
        } catch (e: BackupException) {
            throw e
        } catch (e: Exception) {
            throw BackupException(
                "Cadangan tidak bisa dibuka. Kata sandi salah atau berkas rusak; " +
                    "data di HP ini tidak berubah."
            )
        }
        return parse(plain)
    }

    private fun parse(plain: String): Payload {
        val root = try {
            JSONObject(plain)
        } catch (e: Exception) {
            throw BackupException("Isi cadangan rusak, impor dibatalkan. Data lama aman.")
        }
        fun arr(name: String): JSONArray = root.optJSONArray(name) ?: JSONArray()
        val groups = (0 until arr("groups").length()).map { i ->
            val o = arr("groups").getJSONObject(i)
            GroupIn(
                o.optString("id"), o.optString("name"), o.optString("apiKey"),
                o.optLong("usedBytes"), o.optLong("quotaBytes"),
                o.optBoolean("projected"), o.optString("periodStart"),
                o.optString("periodEnd"), o.optLong("updatedAtUnix"),
                o.optBoolean("officialOk")
            )
        }
        val proxies = (0 until arr("proxies").length()).map { i ->
            val o = arr("proxies").getJSONObject(i)
            ProxyIn(
                o.optString("id"), o.optString("groupId"), o.optString("host"),
                o.optInt("port"), o.optString("username"),
                o.optString("password"), o.optBoolean("stale")
            )
        }
        val vpns = (0 until arr("vpns").length()).map { i ->
            val o = arr("vpns").getJSONObject(i)
            VpnIn(
                o.optString("id"), o.optString("name"),
                o.optString("conf"), o.optString("endpoint")
            )
        }
        val accounts = (0 until arr("accounts").length()).map { i ->
            val o = arr("accounts").getJSONObject(i)
            AccountIn(
                o.optString("id"), o.optString("name"), o.optInt("slot"),
                o.optString("proxyId"), o.optBoolean("noProxy"),
                o.optString("vpnId"), o.optBoolean("keepAwake"),
                o.optString("localeMode", "auto"), o.optString("localePreset"),
                o.optBoolean("avatarManual"), o.optString("avatarPngB64")
            )
        }
        if (groups.any { it.id.isBlank() } || proxies.any { it.id.isBlank() } ||
            vpns.any { it.id.isBlank() } || accounts.any { it.id.isBlank() || it.name.isBlank() }
        ) {
            throw BackupException("Isi cadangan tidak lengkap, impor dibatalkan. Data lama aman.")
        }
        if (accounts.size > 8) {
            throw BackupException("Cadangan berisi lebih dari 8 akun, impor dibatalkan.")
        }
        return Payload(
            createdAt = root.optString("createdAt"),
            groups = groups, proxies = proxies, vpns = vpns, accounts = accounts,
            settings = root.optJSONObject("settings") ?: JSONObject(),
        )
    }

    /**
     * Terapkan cadangan secara transaksional: data baru dibangun utuh dan
     * rahasia disegel ulang Keystore HP ini dulu; Store hanya ditukar
     * bila semuanya valid. [replace] = ganti semua, selain itu gabung
     * (nama akun sama dilewati, grup/VPN/proxy yang sama tidak diduplikat,
     * slot bentrok digeser ke slot bebas, maks 8 akun).
     */
    fun apply(ctx: Context, payload: Payload, replace: Boolean): ImportResult {
        val current = if (replace) Store.Data() else Store.load(ctx)
        val oldAccountIds = Store.load(ctx).accounts.map { it.id }.toSet()

        // --- Grup: sama bila hash API key sama ---
        val groupIdMap = mutableMapOf<String, String>()
        var groupsAdded = 0
        payload.groups.forEach { g ->
            val hash = if (g.apiKey.isBlank()) "" else Store.sha256Hex(g.apiKey)
            val existing = current.groups.firstOrNull {
                hash.isNotBlank() && it.apiKeyHash == hash
            }
            if (existing != null) {
                groupIdMap[g.id] = existing.id
            } else {
                val newId = uniqueId(g.id, current.groups.map { it.id }.toSet(), "grup")
                current.groups += QuotaGroup(
                    id = newId, name = g.name,
                    sealedKey = if (g.apiKey.isBlank()) "" else Crypto.seal(g.apiKey),
                    apiKeyHash = hash,
                    usedBytes = g.usedBytes, quotaBytes = g.quotaBytes,
                    projected = g.projected, periodStart = g.periodStart,
                    periodEnd = g.periodEnd, updatedAtUnix = g.updatedAtUnix,
                    officialOk = g.officialOk,
                    needsKey = g.apiKey.isBlank(),
                )
                groupIdMap[g.id] = newId
                groupsAdded++
            }
        }

        // --- VPN: sama bila nama sama ---
        val vpnIdMap = mutableMapOf<String, String>()
        var vpnsAdded = 0
        payload.vpns.forEach { v ->
            val existing = current.vpns.firstOrNull { it.name.equals(v.name, true) }
            if (existing != null) {
                vpnIdMap[v.id] = existing.id
            } else {
                val newId = uniqueId(v.id, current.vpns.map { it.id }.toSet(), "vpn")
                current.vpns += VpnProfile(
                    id = newId, name = v.name,
                    sealedConf = if (v.conf.isBlank()) "" else Crypto.seal(v.conf),
                    endpoint = v.endpoint,
                )
                vpnIdMap[v.id] = newId
                vpnsAdded++
            }
        }

        // --- Proxy: sama bila host/port/username sama ---
        val proxyIdMap = mutableMapOf<String, String>()
        payload.proxies.forEach { p ->
            val mappedGroup = groupIdMap[p.groupId] ?: p.groupId
            val existing = current.proxies.firstOrNull {
                it.host == p.host && it.port == p.port && it.username == p.username
            }
            if (existing != null) {
                proxyIdMap[p.id] = existing.id
            } else {
                val newId = uniqueId(p.id, current.proxies.map { it.id }.toSet(), "proxy")
                current.proxies += ProxyEntry(
                    id = newId, groupId = mappedGroup, host = p.host,
                    port = p.port, username = p.username,
                    sealedPassword = if (p.password.isBlank()) "" else Crypto.seal(p.password),
                    stale = p.stale,
                )
                proxyIdMap[p.id] = newId
            }
        }

        // --- Akun ---
        var accountsAdded = 0
        var accountsSkipped = 0
        val avatarWrites = mutableListOf<Pair<String, String>>()
        payload.accounts.forEach { a ->
            val sameName = current.accounts.firstOrNull { it.name.equals(a.name, true) }
            if (!replace && sameName != null) {
                accountsSkipped++
                return@forEach
            }
            if (current.accounts.size >= 8) {
                accountsSkipped++
                return@forEach
            }
            val usedSlots = current.accounts.map { it.slot }.toSet()
            val slot = if (a.slot in 1..8 && a.slot !in usedSlots) a.slot
                else (1..8).firstOrNull { it !in usedSlots }
            if (slot == null) {
                accountsSkipped++
                return@forEach
            }
            val newId = uniqueId(a.id, current.accounts.map { it.id }.toSet(), "akun")
            val proxyId = proxyIdMap[a.proxyId].orEmpty()
            val vpnId = vpnIdMap[a.vpnId].orEmpty()
            current.accounts += Account(
                id = newId, name = a.name, slot = slot,
                proxyId = proxyId,
                noProxy = a.noProxy && vpnId.isBlank() && proxyId.isBlank(),
                vpnId = vpnId,
                keepAwake = a.keepAwake,
                localeMode = a.localeMode.ifBlank { "auto" },
                localePreset = a.localePreset,
            )
            if (a.avatarManual && a.avatarPngB64.isNotBlank()) {
                avatarWrites += newId to a.avatarPngB64
            }
            accountsAdded++
        }

        // Semua valid: tukar data, terapkan pengaturan + avatar manual.
        Store.save(ctx, current)
        applySettings(ctx, payload.settings)
        val prefs = ctx.getSharedPreferences("ui", Context.MODE_PRIVATE).edit()
        avatarWrites.forEach { (accountId, b64) ->
            try {
                val bytes = Base64.decode(b64, Base64.NO_WRAP)
                if (bytes.isNotEmpty() && bytes.size <= 2_000_000) {
                    File(ctx.filesDir, "avatar-$accountId.png").writeBytes(bytes)
                    prefs.putBoolean("avatar-manual-$accountId", true)
                }
            } catch (e: Exception) {
                // Avatar gagal bukan alasan membatalkan impor yang sudah valid.
            }
        }
        prefs.apply()
        if (replace) {
            // Berkas akun lama yang tidak ada di cadangan dibersihkan;
            // sesi slot pemilik lain dibersihkan AccountActivity sendiri.
            val newIds = current.accounts.map { it.id }.toSet()
            (oldAccountIds - newIds).forEach { Store.deleteAccountFiles(ctx, it) }
            Store.writeLastRoom(ctx, "dashboard")
        }
        return ImportResult(accountsAdded, accountsSkipped, groupsAdded, vpnsAdded)
    }

    private fun uniqueId(wanted: String, taken: Set<String>, prefix: String): String =
        if (wanted.isNotBlank() && wanted !in taken) wanted else Store.newId(prefix)

    private fun applySettings(ctx: Context, s: JSONObject) {
        val theme = s.optString("theme")
        if (theme in setOf("light", "dark", "system")) Palette.setMode(ctx, theme)
        Store.setAutoSleep(
            ctx,
            on = if (s.has("autoSleep")) s.optBoolean("autoSleep") else null,
            max = if (s.has("autoSleepMax")) s.optInt("autoSleepMax") else null,
            grace = if (s.has("autoSleepGrace")) s.optInt("autoSleepGrace") else null,
        )
        if (s.has("doneNotif")) Store.setDoneNotif(ctx, s.optBoolean("doneNotif"))
        if (s.has("background")) Store.setBackground(ctx, s.optBoolean("background"))
    }
}
