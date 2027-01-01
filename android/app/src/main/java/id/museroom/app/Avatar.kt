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
          if (window.__mrLiveBusy) return 'busy';
          window.__mrLiveBusy = true;
          var statusRe = /(sedang|memeriksa|menanggapi|bekerja|menggenerate|membuat|berpikir|working|thinking|generating|responding|checking)/i;
          var bestStatus = null, bestStatusText = '';
          var nodes = document.querySelectorAll('div,span,p');
          for (var i = 0; i < nodes.length; i++) {
            var el = nodes[i];
            if (el.children.length > 2) continue;
            var t = (el.innerText || '').trim();
            if (!t || t.length > 60 || !statusRe.test(t)) continue;
            var r = el.getBoundingClientRect();
            if (r.width === 0 || r.top > window.innerHeight * 0.45) continue;
            if (!bestStatus || r.top < bestStatus.top) { bestStatus = r; bestStatusText = t; }
          }
          var kind = bestStatus ? 'working' : '';
          var status = bestStatusText;
          function finish(img) {
            window.__mrLive = JSON.stringify({kind: kind, status: status, img: img || ''});
            window.__mrLiveBusy = false;
          }
          var media = Array.prototype.slice.call(
            document.querySelectorAll('img,canvas,video'));
          var best = null, bestScore = -1;
          media.forEach(function(m){
            var r = m.getBoundingClientRect();
            if (r.width < 36 || r.width > 260 || r.height < 36 || r.height > 260) return;
            if (r.top > window.innerHeight * 0.5) return;
            var ratio = r.width / r.height;
            if (ratio < 0.65 || ratio > 1.55) return;
            var hay = ((m.alt||'') + ' ' + (m.className||'') + ' ' +
              (m.getAttribute && m.getAttribute('src') || '')).toLowerCase();
            if (/logo|icon|sprite|emoji|sticker|thumbnail|upload|attachment|banner|cover|file/.test(hay)) return;
            var score = 0;
            if (/avatar|profile|assistant|muse/.test(hay)) score += 10;
            if (r.width >= 56) score += 4;
            if (Math.abs(ratio - 1) < 0.2) score += 3;
            if (bestStatus) {
              var dx = (r.left + r.width/2) - (bestStatus.left + bestStatus.width/2);
              var dy = (r.top + r.height/2) - (bestStatus.top + bestStatus.height/2);
              var dist = Math.sqrt(dx*dx + dy*dy);
              if (dist > 340) return;
              score += Math.max(0, 14 - dist / 28);
            } else if (!/avatar|profile|assistant|muse/.test(hay)) {
              return;
            }
            if (score > bestScore) { bestScore = score; best = m; }
          });
          if (!best) { finish(''); return 'status-only'; }
          try {
            var nw = best.naturalWidth || best.videoWidth || best.width;
            var nh = best.naturalHeight || best.videoHeight || best.height;
            if (!nw || !nh) { finish(''); return 'no-size'; }
            var c = document.createElement('canvas');
            c.width = 256; c.height = 256;
            var x = c.getContext('2d');
            var side = Math.min(nw, nh);
            x.drawImage(best, (nw-side)/2, (nh-side)/2, side, side, 0, 0, 256, 256);
            finish(c.toDataURL('image/png'));
            return 'frame';
          } catch (e) {
            if (best.tagName === 'IMG' && best.src) {
              fetch(best.currentSrc || best.src, {credentials: 'include'})
                .then(function(r){ return r.blob(); })
                .then(function(b){
                  var fr = new FileReader();
                  fr.onload = function(){ finish(fr.result); };
                  fr.onerror = function(){ finish(''); };
                  fr.readAsDataURL(b);
                })
                .catch(function(){ finish(''); });
              return 'fetch';
            }
            finish('');
            return 'blocked';
          }
        })()
    """.trimIndent()
}
