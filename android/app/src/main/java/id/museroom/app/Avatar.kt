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
     * JS penangkap avatar di halaman Muse akun ini. Mencari <img> yang
     * paling mirip avatar (persegi, ukuran tampil kecil, alt/class/src
     * berbau avatar/profile/assistant), menggambarnya ke canvas 192px,
     * hasil data URL disimpan di window.__mrAvatar untuk dibaca Kotlin.
     * Bila canvas terhalang CORS, fetch dengan kredensial sesi halaman ini
     * sendiri lalu baca sebagai data URL. Tidak ada permintaan ke luar
     * halaman dan tidak ada data sesi yang keluar dari WebView.
     */
    val CAPTURE_JS = """
        (function(){
          if (window.__mrAvatarBusy) return 'busy';
          window.__mrAvatarBusy = true;
          window.__mrAvatar = '';
          function score(img){
            var r = img.getBoundingClientRect();
            if (r.width < 18 || r.width > 140 || r.height < 18 || r.height > 140) return -1;
            if (!img.naturalWidth || img.naturalWidth < 48) return -1;
            var ratio = img.naturalWidth / img.naturalHeight;
            if (ratio < 0.7 || ratio > 1.45) return -1;
            var hay = ((img.alt||'') + ' ' + (img.className||'') + ' ' +
              (img.getAttribute('src')||'')).toLowerCase();
            if (/logo|icon|sprite|emoji|sticker|thumbnail|upload|attachment|banner|cover/.test(hay)) return -1;
            var s = 0;
            if (/avatar|profile|assistant|muse/.test(hay)) s += 10;
            if (Math.abs(ratio - 1) < 0.15) s += 3;
            if (r.width >= 24 && r.width <= 72) s += 2;
            var st = window.getComputedStyle(img);
            if (parseFloat(st.borderRadius) >= r.width / 3) s += 4;
            return s;
          }
          var imgs = Array.prototype.slice.call(document.querySelectorAll('img'));
          var best = null, bestScore = 4;
          imgs.forEach(function(img){
            var s = score(img);
            if (s > bestScore) { bestScore = s; best = img; }
          });
          if (!best) { window.__mrAvatarBusy = false; return 'none'; }
          function done(url){ window.__mrAvatar = url || ''; window.__mrAvatarBusy = false; }
          try {
            var c = document.createElement('canvas');
            c.width = 192; c.height = 192;
            var x = c.getContext('2d');
            var side = Math.min(best.naturalWidth, best.naturalHeight);
            x.drawImage(best,
              (best.naturalWidth - side) / 2, (best.naturalHeight - side) / 2,
              side, side, 0, 0, 192, 192);
            done(c.toDataURL('image/png'));
            return 'canvas';
          } catch (e) { }
          fetch(best.currentSrc || best.src, {credentials: 'include'})
            .then(function(r){ return r.blob(); })
            .then(function(b){
              var fr = new FileReader();
              fr.onload = function(){ done(fr.result); };
              fr.onerror = function(){ done(''); };
              fr.readAsDataURL(b);
            })
            .catch(function(){ done(''); });
          return 'fetch';
        })()
    """.trimIndent()
}
