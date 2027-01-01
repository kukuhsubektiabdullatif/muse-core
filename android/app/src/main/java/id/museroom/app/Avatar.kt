package id.museroom.app

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Base64
import java.io.File
import java.io.FileOutputStream

/**
 * Avatar tiap akun Muse. Sumbernya halaman Muse yang login di slot akun
 * itu sendiri (ditangkap AccountActivity dari DOM halamannya), atau gambar
 * pilihan Kukuh dari galeri lewat menu akun. Cache satu berkas per akun di
 * filesDir: proses slot menulis berkas akunnya sendiri, dashboard dan
 * kepala chat membacanya. Hanya gambar yang berpindah antarproses, sesi
 * dan cookie tiap slot tidak pernah disentuh berkas ini.
 */
object Avatar {
    private fun file(ctx: Context, accountId: String) =
        File(ctx.filesDir, "avatar-$accountId.png")

    fun exists(ctx: Context, accountId: String): Boolean = file(ctx, accountId).exists()

    fun load(ctx: Context, accountId: String): Bitmap? = try {
        val f = file(ctx, accountId)
        if (!f.exists()) null else BitmapFactory.decodeFile(f.absolutePath)
    } catch (e: Exception) { null }

    /** Simpan bitmap sebagai avatar akun: crop tengah persegi, maks 256px. */
    fun save(ctx: Context, accountId: String, src: Bitmap): Boolean = try {
        val side = minOf(src.width, src.height)
        val cropped = Bitmap.createBitmap(
            src, (src.width - side) / 2, (src.height - side) / 2, side, side
        )
        val scaled = if (side > 256)
            Bitmap.createScaledBitmap(cropped, 256, 256, true) else cropped
        val tmp = File(ctx.filesDir, "avatar-$accountId.tmp")
        FileOutputStream(tmp).use { out ->
            scaled.compress(Bitmap.CompressFormat.PNG, 100, out)
        }
        tmp.renameTo(file(ctx, accountId))
    } catch (e: Exception) { false }

    /** Simpan dari data URL hasil tangkapan halaman (base64). */
    fun saveDataUrl(ctx: Context, accountId: String, dataUrl: String): Boolean {
        val comma = dataUrl.indexOf(',')
        if (comma < 0 || !dataUrl.startsWith("data:image")) return false
        val bytes = try {
            Base64.decode(dataUrl.substring(comma + 1), Base64.DEFAULT)
        } catch (e: Exception) { return false }
        if (bytes.isEmpty() || bytes.size > 2_000_000) return false
        val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return false
        if (bmp.width < 32 || bmp.height < 32) return false
        return save(ctx, accountId, bmp)
    }

    /**
     * Hapus sekali cache avatar tangkapan lama (termasuk salah tangkap
     * ikon berkas) saat naik ke cara crop WebView. Avatar manual galeri
     * tidak disentuh.
     */
    fun clearStaleOnce(ctx: Context) {
        val prefs = ctx.getSharedPreferences("ui", Context.MODE_PRIVATE)
        if (prefs.getInt("avatar-cache-version", 0) >= 2) return
        ctx.filesDir.listFiles()?.forEach { f ->
            if (f.name.startsWith("avatar-") && f.name.endsWith(".png")) {
                val id = f.name.removePrefix("avatar-").removeSuffix(".png")
                if (!prefs.getBoolean("avatar-manual-$id", false)) f.delete()
            }
        }
        prefs.edit().putInt("avatar-cache-version", 2).apply()
    }

    fun delete(ctx: Context, accountId: String) {
        try { file(ctx, accountId).delete() } catch (e: Exception) { }
    }

    /**
     * JS cermin avatar hidup Muse sebenarnya. Avatar Muse tampil sebagai
     * elemen hidup di tengah atas chat (maskot berpose + nama + status
     * "sedang bekerja/menanggapi/..."), bukan <img> statis kecil. JS ini:
     * 1. mencari teks status dikenal di area atas halaman,
     * 2. mencari elemen gambar/canvas/video maskot terdekat dari status itu
     *    (persegi, cukup besar, di area atas) — ikon berkas/thumbnail di
     *    badan chat ditolak karena jauh dari status dan kecil,
     * 3. menggambar frame-nya ke canvas 256px.
     * Hasil JSON di window.__mrLive: {kind, status, img}. kind "working"
     * bila status menunjukkan Muse sedang mengerjakan, "" bila idle.
     * Dipanggil berkala oleh pemantau akun bangun, jadi pose dashboard
     * mengikuti pose di dalam dan statusnya sama.
     */
    val LIVE_JS = """
        (function(){
          var statusRe = /(sedang bekerja|sedang menanggapi|sedang memeriksa|memeriksa|sedang berpikir|sedang membuat|menggenerate|thinking|working|generating|responding|checking)/i;
          var best = null, bestText = '', bestScore = -1;
          var nodes = document.querySelectorAll('div,span,p');
          for (var i = 0; i < nodes.length; i++) {
            var el = nodes[i];
            if (el.children.length > 2) continue;
            var t = (el.innerText || '').trim();
            if (!t || t.length > 60 || !statusRe.test(t)) continue;
            var r = el.getBoundingClientRect();
            if (r.width === 0 || r.width > window.innerWidth * 0.75) continue;
            if (r.top < 0 || r.top > window.innerHeight * 0.28) continue;
            var cx = r.left + r.width / 2;
            var off = Math.abs(cx - window.innerWidth / 2);
            if (off > window.innerWidth * 0.28) continue;
            var score = 100 - off / 4 - r.top / 8;
            if (score > bestScore) { bestScore = score; best = r; bestText = t; }
          }
          return JSON.stringify({kind: best ? 'working' : '', status: bestText});
        })()
    """.trimIndent()
}
