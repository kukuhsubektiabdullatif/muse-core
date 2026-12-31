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

    private fun getJson(url: String, apiKey: String): Any {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 15_000
            readTimeout = 20_000
            setRequestProperty("Authorization", "Token $apiKey")
            setRequestProperty("Accept", "application/json")
        }
        try {
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val text = stream?.bufferedReader()?.use(BufferedReader::readText).orEmpty()
            if (code !in 200..299) {
                throw FetchException(
                    when (code) {
                        401, 403 -> "API key ditolak Webshare (cek key-nya)"
                        429 -> "Webshare membatasi permintaan, coba lagi sebentar"
                        else -> "Webshare menjawab HTTP $code"
                    }
                )
            }
            val trimmed = text.trim()
            return if (trimmed.startsWith("[")) JSONArray(trimmed) else JSONObject(trimmed)
        } catch (e: FetchException) {
            throw e
        } catch (e: Exception) {
            throw FetchException("gagal menghubungi Webshare: ${e.javaClass.simpleName}")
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
    fun fetchGroup(apiKey: String): FetchedGroup {
        // 1. Daftar proxy (10 proxy kelompok ini).
        val listAny = getJson(LIST_URL, apiKey)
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
        if (proxies.isEmpty()) throw FetchException("daftar proxy Webshare kosong")

        // 2. Langganan: id plan skalar di field "plan", tanggal periode.
        val subs = resultsOf(getJson(SUBSCRIPTION_URL, apiKey))
        if (subs.isEmpty()) throw FetchException("langganan Webshare tidak ditemukan")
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
        var quotaBytes = 0L
        if (planId.isNotBlank()) {
            try {
                val detail = getJson(PLAN_DETAIL_URL + planId + "/", apiKey)
                val planObj = resultsOf(detail).firstOrNull()
                if (planObj != null) {
                    val limit = numOf(planObj, "bandwidth_limit", "bandwidth_gb", "bandwidth", "limit", "quota")
                    if (limit != null && limit > 0) {
                        quotaBytes = if (limit > 10_000) limit.toLong()
                        else (limit * 1024.0 * 1024.0 * 1024.0).toLong()
                    }
                }
            } catch (e: FetchException) {
                // Kuota belum terbaca bukan alasan menggagalkan kelompok;
                // UI menampilkan "kuota belum terbaca", bukan angka karangan.
            }
        }

        // 4. Pemakaian resmi periode ini (termasuk pemakaian luar MuseRoom).
        var usedBytes = 0L
        var projected = false
        var officialOk = false
        val startIso = periodStart.take(10).ifBlank { "2020-01-01" } + "T00:00:00Z"
        val endIso = periodEnd.take(10).ifBlank { "2100-01-01" } + "T23:59:59Z"
        val statsUrl = STATS_URL +
            "?timestamp__gte=" + URLEncoder.encode(startIso, "UTF-8") +
            "&timestamp__lte=" + URLEncoder.encode(endIso, "UTF-8") +
            if (planId.isNotBlank()) "&plan_id=$planId" else ""
        try {
            val stats = resultsOf(getJson(statsUrl, apiKey)).firstOrNull()
            if (stats != null) {
                val total = numOf(stats, "bandwidth_total", "total_bandwidth", "bandwidth_used", "bandwidth", "usage", "used")
                val proj = numOf(stats, "bandwidth_projected", "projected_bandwidth")
                when {
                    total != null -> { usedBytes = total.toLong(); officialOk = true }
                    proj != null -> { usedBytes = proj.toLong(); projected = true; officialOk = true }
                }
            }
        } catch (e: FetchException) {
            if (planId.isBlank()) throw e
            // Coba tanpa plan_id, sama seperti fallback desktop.
            val retryUrl = STATS_URL +
                "?timestamp__gte=" + URLEncoder.encode(startIso, "UTF-8") +
                "&timestamp__lte=" + URLEncoder.encode(endIso, "UTF-8")
            val stats = resultsOf(getJson(retryUrl, apiKey)).firstOrNull()
            val total = stats?.let { numOf(it, "bandwidth_total", "total_bandwidth", "bandwidth_used", "bandwidth", "usage", "used") }
            if (total != null) { usedBytes = total.toLong(); officialOk = true }
        }
        if (!officialOk) throw FetchException("pemakaian resmi Webshare belum terbaca")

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
