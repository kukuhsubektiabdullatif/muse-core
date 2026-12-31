package id.museroom.app

import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Klien Webshare, mengikuti endpoint dan parser yang sudah terbukti di
 * MuseRoom desktop. API key hanya dikirim ke Webshare, tidak dilog.
 */
object Webshare {
    private const val LIST_URL =
        "https://proxy.webshare.io/api/v2/proxy/list/?mode=direct&page=1&page_size=25"
    private const val SUBSCRIPTION_URL = "https://proxy.webshare.io/api/v2/subscription/"
    private const val STATS_URL = "https://proxy.webshare.io/api/v2/stats/aggregate/"
    private const val PLAN_DETAIL_URL = "https://proxy.webshare.io/api/v2/subscription/plan/"

    data class FetchedProxy(
        val host: String, val port: Int, val username: String, val password: String,
    )

    data class FetchedGroup(
        val proxies: List<FetchedProxy>,
        val usedBytes: Long,
        val quotaBytes: Long,
        val projected: Boolean,
        val periodStart: String,
        val periodEnd: String,
    )

    class FetchException(message: String) : Exception(message)

    private fun sanitize(text: String, apiKey: String): String =
        text.replace(apiKey, "[API key disembunyikan]").trim().take(300)

    private fun detailOf(text: String, apiKey: String): String {
        val raw = try {
            val o = JSONObject(text)
            when (val d = o.opt("detail")) {
                is String -> d
                is JSONObject -> d.keys().asSequence()
                    .mapNotNull { k -> d.optString(k).takeIf { it.isNotBlank() } }
                    .firstOrNull().orEmpty()
                else -> o.optString("message").ifBlank { o.optString("error") }.ifBlank {
                    // Error validasi per-field, mis. {"timestamp__gte":["..."]}
                    o.keys().asSequence().mapNotNull { k ->
                        val v = o.opt(k)
                        val msg = when (v) {
                            is JSONArray -> v.optString(0)
                            is String -> v
                            else -> ""
                        }
                        if (msg.isNotBlank()) "$k: $msg" else null
                    }.joinToString("; ")
                }
            }
        } catch (_: Exception) { "" }
        return sanitize(raw, apiKey)
    }

    private fun getJson(stage: String, url: String, apiKey: String): Any {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 15_000
            readTimeout = 20_000
            setRequestProperty("Authorization", "Token $apiKey")
            setRequestProperty("Accept", "application/json")
            setRequestProperty("User-Agent", "MuseRoom-Android")
        }
        try {
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader()?.use(BufferedReader::readText).orEmpty()
            if (code !in 200..299) {
                val detail = detailOf(text, apiKey)
                val reason = when (code) {
                    401, 403 -> "API key ditolak Webshare (cek key-nya)"
                    429 -> "Webshare membatasi permintaan, coba lagi sebentar"
                    else -> "Webshare menjawab HTTP $code"
                }
                throw FetchException(
                    "Tahap $stage gagal: $reason (HTTP $code)" +
                        if (detail.isNotBlank()) ": $detail" else ""
                )
            }
            val trimmed = text.trim()
            return if (trimmed.startsWith("[")) JSONArray(trimmed) else JSONObject(trimmed)
        } catch (e: FetchException) {
            throw e
        } catch (e: Exception) {
            throw FetchException(
                "Tahap $stage gagal menghubungi Webshare: " +
                    sanitize(e.message ?: e.javaClass.simpleName, apiKey)
            )
        } finally {
            conn.disconnect()
        }
    }

    private fun resultsOf(any: Any): List<JSONObject> = when (any) {
        is JSONArray -> (0 until any.length()).mapNotNull { any.optJSONObject(it) }
        is JSONObject -> {
            val arr = any.optJSONArray("results") ?: any.optJSONArray("data")
            if (arr != null) (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
            else listOf(any)
        }
        else -> emptyList()
    }

    private fun numOf(o: JSONObject, vararg keys: String): Double? {
        for (k in keys) {
            if (o.has(k) && !o.isNull(k)) {
                val v = o.opt(k)
                when (v) {
                    is Number -> return v.toDouble()
                    is String -> v.toDoubleOrNull()?.let { return it }
                }
            }
        }
        return null
    }

    private fun strOf(o: JSONObject, vararg keys: String): String {
        for (k in keys) {
            val v = o.optString(k)
            if (v.isNotBlank()) return v
        }
        return ""
    }

    /**
     * Ambil semua data kelompok sekaligus: daftar proxy, langganan, detail
     * plan (batas kuota), dan pemakaian resmi. Semua-atau-gagal: pemanggil
     * hanya menyimpan bila fungsi ini berhasil penuh.
     */
    fun fetchGroup(rawApiKey: String): FetchedGroup {
        val apiKey = rawApiKey.trim()
        if (apiKey.isBlank() || apiKey.any { it.isWhitespace() || it.code < 32 || it.code == 127 } ||
            apiKey.length > 256
        ) throw FetchException("API key Webshare tidak valid (cek tidak ada spasi di tengah key)")
        // 1. Daftar proxy (10 proxy kelompok ini).
        val listAny = getJson("proxy list", LIST_URL, apiKey)
        val proxies = resultsOf(listAny).mapNotNull { o ->
            val host = strOf(o, "proxy_address", "host", "address")
            val port = numOf(o, "port", "proxy_port")?.toInt() ?: 0
            if (host.isBlank() || port <= 0) null else FetchedProxy(
                host = host,
                port = port,
                username = strOf(o, "username"),
                password = strOf(o, "password"),
            )
        }
        if (proxies.isEmpty()) throw FetchException("Tahap proxy list gagal: daftar proxy Webshare kosong")

        // 2. Langganan: id plan skalar di field "plan", tanggal periode.
        val subs = resultsOf(getJson("subscription", SUBSCRIPTION_URL, apiKey))
        if (subs.isEmpty()) throw FetchException("Tahap subscription gagal: langganan Webshare tidak ditemukan")
        val sub = subs.firstOrNull {
            strOf(it, "status").equals("active", true) || it.optBoolean("is_active")
        } ?: subs.first()
        val planId = when (val p = sub.opt("plan")) {
            is Number -> p.toLong().toString()
            is String -> p
            is JSONObject -> strOf(p, "id")
            else -> ""
        }
        val periodStart = strOf(sub, "start_date", "period_start", "created_at")
        val periodEnd = strOf(sub, "end_date", "period_end", "expires_at")

        // 3. Detail plan: bandwidth_limit dalam GB (0 = tidak terbaca).
        // Gagal detail dicoba lewat daftar plan, sama seperti desktop;
        // errornya disimpan untuk ditampilkan bila kuota tetap 0.
        var quotaBytes = 0L
        var planError = ""
        fun quotaFrom(obj: JSONObject?): Long {
            if (obj == null) return 0L
            val limit = numOf(obj, "bandwidth_limit", "bandwidth_gb", "bandwidth", "limit", "quota")
            return if (limit != null && limit > 0) {
                if (limit > 10_000) limit.toLong()
                else (limit * 1024.0 * 1024.0 * 1024.0).toLong()
            } else 0L
        }
        if (planId.isNotBlank()) {
            try {
                quotaBytes = quotaFrom(resultsOf(getJson("plan", PLAN_DETAIL_URL + planId + "/", apiKey)).firstOrNull())
            } catch (e: FetchException) {
                planError = e.message.orEmpty()
            }
            if (quotaBytes <= 0L) {
                try {
                    val plans = resultsOf(getJson("plan", PLAN_DETAIL_URL, apiKey))
                    quotaBytes = quotaFrom(plans.firstOrNull { strOf(it, "id") == planId })
                    if (quotaBytes <= 0L) {
                        quotaBytes = plans.map { quotaFrom(it) }.firstOrNull { it > 0 } ?: 0L
                    }
                } catch (e: FetchException) {
                    planError = listOf(planError, e.message.orEmpty())
                        .filter { it.isNotBlank() }.joinToString("; ")
                }
            }
        }

        // 4. Pemakaian resmi periode ini (termasuk pemakaian luar MuseRoom).
        // Subscription bisa membawa plan lama yang stats-nya ditolak
        // ("You do not have access to the target plan"); desktop mencoba
        // tiap plan lalu terakhir tanpa plan_id. Android samakan.
        var usedBytes = 0L
        var projected = false
        var officialOk = false
        // Rentang harus valid: tanggal subscription kosong/format beda dulu
        // jadi 2020..2100 dan Webshare menolak HTTP 400. Desktop memakai
        // tanggal plan apa adanya; Android samakan bila valid, bila tidak
        // pakai siklus berjalan (31 hari terakhir s.d. hari ini).
        fun validDate(raw: String): java.time.LocalDate? = try {
            java.time.LocalDate.parse(raw.take(10))
        } catch (_: Exception) { null }
        val today = java.time.LocalDate.now(java.time.ZoneOffset.UTC)
        val endDate = validDate(periodEnd) ?: today
        var startDate = validDate(periodStart) ?: endDate.minusDays(31)
        if (startDate.isAfter(endDate) || startDate.isBefore(endDate.minusDays(62))) {
            startDate = endDate.minusDays(31)
        }
        // Docs resmi (apidocs.webshare.io/proxystats/aggregate):
        // timestamp__lte tidak boleh setelah subscription.end_date,
        // timestamp__gte maks 90 hari dan sebelum lte; default-nya
        // gte=start_date, lte=end_date. Jadi coba TANPA timestamp dulu
        // (default periode subscription), fallback gte=start &
        // lte=min(end, sekarang).
        val lteDate = minOf(endDate, today)
        val ranges = listOf<Pair<String, String>?>(
            null,
            startDate.toString() + "T00:00:00Z" to lteDate.toString() + "T23:59:59Z",
        ).distinct()
        fun statsUrl(forPlanId: String, range: Pair<String, String>?): String {
            val params = mutableListOf<String>()
            if (range != null) {
                params += "timestamp__gte=" + URLEncoder.encode(range.first, "UTF-8")
                params += "timestamp__lte=" + URLEncoder.encode(range.second, "UTF-8")
            }
            if (forPlanId.isNotBlank()) {
                params += "plan_id=" + URLEncoder.encode(forPlanId, "UTF-8")
            }
            return STATS_URL + if (params.isEmpty()) "" else "?" + params.joinToString("&")
        }
        val candidatePlanIds = (listOf(planId) + subs.map { sub2 ->
            when (val p = sub2.opt("plan")) {
                is Number -> p.toLong().toString()
                is String -> p
                is JSONObject -> strOf(p, "id")
                else -> ""
            }
        }).filter { it.isNotBlank() }.distinct()
        val attempts = candidatePlanIds + listOf("")
        val statsErrors = mutableListOf<String>()
        for (attemptPlanId in attempts) {
          for (range in ranges) {
            try {
                val stats = resultsOf(getJson("stats", statsUrl(attemptPlanId, range), apiKey)).firstOrNull()
                if (stats != null) {
                    val total = numOf(stats, "bandwidth_total", "total_bandwidth", "bandwidth_used", "bandwidth", "usage", "used")
                    val proj = numOf(stats, "bandwidth_projected", "projected_bandwidth")
                    when {
                        total != null -> { usedBytes = total.toLong(); officialOk = true }
                        proj != null -> { usedBytes = proj.toLong(); projected = true; officialOk = true }
                    }
                }
                if (officialOk) break
                statsErrors += "Tahap stats" +
                    (if (attemptPlanId.isBlank()) " (tanpa plan_id)" else " (plan_id $attemptPlanId)") +
                    ": pemakaian resmi belum terbaca dari respons"
            } catch (e: FetchException) {
                statsErrors += (e.message.orEmpty() +
                    if (attemptPlanId.isBlank()) " (tanpa plan_id)" else " (plan_id $attemptPlanId)")
            }
          }
          if (officialOk) break
        }
        if (!officialOk) throw FetchException(
            "Pemakaian resmi Webshare belum terbaca. " + statsErrors.joinToString(" | ") +
                if (planError.isNotBlank()) " | $planError" else ""
        )
        if (quotaBytes <= 0L) {
            // Angka resmi terbaca tapi batas kuota tidak: tampilkan sebabnya
            // penuh, jangan simpan kelompok setengah terbaca (sama desktop).
            throw FetchException(
                "Pemakaian resmi terbaca, tapi batas kuota plan belum terbaca." +
                    if (planError.isNotBlank()) " $planError"
                    else " Tahap plan: bandwidth_limit kosong/0 di detail dan daftar plan."
            )
        }

        return FetchedGroup(
            proxies = proxies,
            usedBytes = usedBytes,
            quotaBytes = quotaBytes,
            projected = projected,
            periodStart = periodStart,
            periodEnd = periodEnd,
        )
    }
}
