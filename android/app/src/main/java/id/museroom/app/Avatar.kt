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
        if (prefs.getInt("avatar-cache-version", 0) >= 3) return
        ctx.filesDir.listFiles()?.forEach { f ->
            if (f.name.startsWith("avatar-") && f.name.endsWith(".png")) {
                val id = f.name.removePrefix("avatar-").removeSuffix(".png")
                if (!prefs.getBoolean("avatar-manual-$id", false)) f.delete()
            }
        }
        prefs.edit().putInt("avatar-cache-version", 3).apply()
    }

    fun delete(ctx: Context, accountId: String) {
        try { file(ctx, accountId).delete() } catch (e: Exception) { }
    }

    /**
     * JS cermin avatar hidup, cara desktop MuseRoom (profile.rs):
     * avatar Muse adalah elemen <video> melingkar (blob, berputar),
     * frame-nya digambar ke canvas. Di sini frame yang sedang tampil
     * diambil tiap pemantauan supaya pose dashboard mengikuti animasi
     * di dalam (idle/bekerja), bukan crop tampilan yang menangkap pill
     * nama. Status dibaca dari pill tengah atas saja.
     * Hasil JSON: {kind, status, img(dataURL PNG 192px atau "")}.
     */
    val LIVE_JS = """
        (function(){
          var statusRe = /(sedang bekerja|sedang menanggapi|sedang memeriksa|memeriksa|sedang berpikir|sedang membuat|menggenerate|thinking|working|generating|responding|checking)/i;
          var bestText = '', bestScore = -1;
          var nodes = document.querySelectorAll('div,span,p');
          for (var i = 0; i < nodes.length; i++) {
            var el = nodes[i];
            if (el.children.length > 2) continue;
            var t = (el.innerText || '').trim();
            if (!t || t.length > 60 || !statusRe.test(t)) continue;
            var r = el.getBoundingClientRect();
            if (r.width === 0 || r.width > window.innerWidth * 0.75) continue;
            if (r.top < 0 || r.top > window.innerHeight * 0.28) continue;
            var off = Math.abs(r.left + r.width / 2 - window.innerWidth / 2);
            if (off > window.innerWidth * 0.28) continue;
            var score = 100 - off / 4 - r.top / 8;
            if (score > bestScore) { bestScore = score; bestText = t; }
          }
          function isAvatarVideo(v) {
            var r = v.getBoundingClientRect();
            var cls = (v.className && v.className.toString()) || '';
            if (r.width < 24 || r.width > 300) return false;
            if (Math.abs(r.width - r.height) > 8) return false;
            if (r.bottom < 0 || r.top > window.innerHeight * 0.6) return false;
            return /rounded|circle|inherit|avatar/i.test(cls) || Math.abs(r.width - r.height) <= 2;
          }
          var videos = Array.from(document.querySelectorAll('video')).filter(isAvatarVideo);
          videos.sort(function(a,b){ return b.getBoundingClientRect().width - a.getBoundingClientRect().width; });
          var img = '';
          for (var j = 0; j < videos.length && !img; j++) {
            var v = videos[j];
            if (v.readyState < 2 || !v.videoWidth) continue;
            try {
              var c = document.createElement('canvas');
              c.width = 192; c.height = 192;
              c.getContext('2d').drawImage(v, 0, 0, 192, 192);
              img = c.toDataURL('image/png');
            } catch (e) { img = ''; }
          }
          var reply = '';
          var blocks = document.querySelectorAll('div,p');
          for (var k = blocks.length - 1; k >= 0 && !reply; k--) {
            var b = blocks[k];
            if (b.children.length > 6) continue;
            var bt = (b.innerText || '').trim();
            if (bt.length < 20 || bt.length > 2500) continue;
            var br = b.getBoundingClientRect();
            if (br.width < window.innerWidth * 0.45) continue;
            if (br.bottom < window.innerHeight * 0.15) continue;
            if (/kirim pesan|send a message/i.test(bt)) continue;
            reply = bt.slice(0, 800);
          }
          return JSON.stringify({kind: bestText ? 'working' : '', status: bestText, img: img, videos: videos.length, reply: reply});
        })()
    """.trimIndent()
}
