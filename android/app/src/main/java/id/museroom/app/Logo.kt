package id.museroom.app

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.ImageView
import android.widget.LinearLayout

/**
 * Logo MuseRoom ASLI, bukan gambar ulang. Dua berkas pilihan Kukuh:
 * lockup ada teks (assets/logo_lockup.png, crop piksel persis dari
 * logo-museroom.png) dan pintu tanpa teks (assets/logo_door.png, persis
 * ikon aplikasi). Keduanya didecode ulang dari base64 teks saat build
 * (konektor GitHub hanya bisa push teks), pikselnya tidak diubah.
 */
object LogoAssets {
    private var lockupBmp: Bitmap? = null
    private var doorBmp: Bitmap? = null

    fun lockup(ctx: Context): Bitmap? {
        if (lockupBmp == null) lockupBmp = load(ctx, "logo_lockup.png")
        return lockupBmp
    }

    fun door(ctx: Context): Bitmap? {
        if (doorBmp == null) doorBmp = load(ctx, "logo_door.png")
        return doorBmp
    }

    private fun load(ctx: Context, name: String): Bitmap? = try {
        ctx.assets.open(name).use { BitmapFactory.decodeStream(it) }
    } catch (e: Exception) {
        null
    }
}

/** Logo lockup asli ada teks, di atas hitam membulat seperti aslinya. */
fun logoLockup(ctx: Context, heightDp: Int = 56): ImageView =
    ImageView(ctx).apply {
        setImageBitmap(LogoAssets.lockup(ctx))
        scaleType = ImageView.ScaleType.FIT_CENTER
        background = GradientDrawable().apply {
            setColor(0xFF000000.toInt())
            cornerRadius = ctx.dp(14).toFloat()
        }
        setPadding(ctx.dp(10), ctx.dp(6), ctx.dp(10), ctx.dp(6))
        contentDescription = "Logo MuseRoom"
        // Aspek crop lockup asli 949x459.
        layoutParams = LinearLayout.LayoutParams(ctx.dp(heightDp * 207 / 100), ctx.dp(heightDp))
    }

/** Logo pintu asli tanpa teks. */
fun logoMark(ctx: Context, sizeDp: Int = 44): ImageView =
    ImageView(ctx).apply {
        setImageBitmap(LogoAssets.door(ctx))
        scaleType = ImageView.ScaleType.FIT_CENTER
        background = GradientDrawable().apply {
            setColor(0xFF000000.toInt())
            cornerRadius = ctx.dp(12).toFloat()
        }
        contentDescription = "Logo MuseRoom"
        layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
    }

/**
 * Animasi pembuka presisi dari piksel logo asli, dalam geometri final
 * lockup (949x459) yang sama dari awal sampai akhir: pintu mulai
 * tertutup penuh, daunnya membuka jelas dengan cahaya celah emas,
 * teks "Muse" lalu "Room" (crop piksel asli) menyatu ke posisi
 * persisnya, dan frame akhir digambar HANYA dari berkas
 * logo_lockup.png utuh apa adanya, tanpa transform/alpha/lapisan
 * tambahan. Ketuk lewati, hanya buka dingin ke beranda.
 *
 * Koordinat terukur dari piksel lockup: teks x<540, pintu x>=588,
 * daun hitam final tepi kanan x=762 (y 119..392), bukaan putih
 * x 762..829, gagang x 724..745 y 236..248. Partisi crop x=565
 * berada di celah kosong 540..587, jadi komposit crop pada posisi
 * final identik piksel dengan lockup utuh.
 */
class LogoSplashView(ctx: Context) : View(ctx) {
    var progress: Float = 0f
        set(v) { field = v.coerceIn(0f, 1f); invalidate() }

    private fun phase(from: Float, to: Float): Float {
        val t = ((progress - from) / (to - from)).coerceIn(0f, 1f)
        return t * t * (3f - 2f * t) // smoothstep
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        canvas.drawColor(0xFF000000.toInt())
        val lockup = LogoAssets.lockup(context) ?: return
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

        // Geometri final yang sama sepanjang animasi.
        val lw = minOf(w * 0.86f, h * 0.86f * lockup.width / lockup.height)
        val lh = lw * lockup.height / lockup.width
        val lx = (w - lw) / 2f
        val ly = (h - lh) / 2f
        val dst = RectF(lx, ly, lx + lw, ly + lh)
        fun sx(x: Float) = lx + lw * x / lockup.width
        fun sy(y: Float) = ly + lh * y / lockup.height

        // Frame akhir: hanya lockup asli utuh, tanpa lapisan lain.
        if (progress >= 0.82f) {
            paint.alpha = 255
            canvas.drawBitmap(lockup, null, dst, paint)
            return
        }

        val open = phase(0.10f, 0.72f)
        val museIn = phase(0.18f, 0.58f)
        val roomIn = phase(0.34f, 0.74f)

        // Pintu: crop asli pada posisi final persis.
        paint.alpha = 255
        canvas.drawBitmap(
            lockup, Rect(565, 0, lockup.width, lockup.height),
            RectF(sx(565f), ly, lx + lw, ly + lh), paint
        )

        // Daun tertutup -> terbuka: poligon hitam menutupi bukaan putih
        // di kanan daun final; tepi kanannya bergerak dari bingkai
        // (x=830) ke tepi daun asli (x=762) sampai poligon lenyap dan
        // yang tersisa persis piksel logo asli.
        if (open < 1f) {
            val edgeTopX = 830f + (762f - 830f) * open
            val edgeTopY = 66f + (119f - 66f) * open
            val edgeBotY = 392f
            // Cahaya celah emas di sepanjang tepi daun yang bergerak.
            if (open > 0f) {
                val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = Palette.GOLD
                    alpha = (170f * kotlin.math.sin(open * Math.PI).toFloat()).toInt()
                    strokeWidth = lw * 0.012f
                    strokeCap = Paint.Cap.ROUND
                }
                canvas.drawLine(sx(edgeTopX), sy(edgeTopY), sx(edgeTopX), sy(edgeBotY), glow)
            }
            // Poligon daun utuh: sudut kiri atas/bawah bergerak dari
            // bingkai dalam (tertutup) ke sudut daun asli (terbuka),
            // sehingga tidak ada segitiga putih tersisa dan tidak ada
            // lompatan saat poligon berhenti digambar.
            val leaf = android.graphics.Path().apply {
                moveTo(sx(642f), sy(66f + (82f - 66f) * open))
                lineTo(sx(edgeTopX), sy(edgeTopY))
                lineTo(sx(edgeTopX), sy(edgeBotY))
                lineTo(sx(642f), sy(392f + (353f - 392f) * open))
                close()
            }
            canvas.drawPath(leaf, Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0xFF000000.toInt()
            })
            // Gagang digambar ulang di posisi aslinya persis (poligon
            // daun menutupinya); bagian kiri daun tidak bergerak, jadi
            // gagang diam dan menyatu kembali dengan piksel asli.
            canvas.drawLine(
                sx(724f), sy(245f), sx(745f), sy(239f),
                Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = 0xFFFFFFFF.toInt()
                    strokeWidth = lh * 0.026f
                    strokeCap = Paint.Cap.ROUND
                }
            )
        }

        // Teks crop asli menyatu: "Muse" lalu "Room" meluncur dari kiri
        // dan memudar masuk ke posisi final persisnya (offset 0, alpha
        // penuh di akhir fase = piksel logo asli).
        fun drawText(srcTop: Int, srcBottom: Int, t: Float) {
            if (t <= 0f) return
            val dx = -lw * 0.045f * (1f - t)
            paint.alpha = (255f * t).toInt()
            canvas.drawBitmap(
                lockup, Rect(0, srcTop, 565, srcBottom),
                RectF(lx + dx, sy(srcTop.toFloat()), sx(565f) + dx, sy(srcBottom.toFloat())),
                paint
            )
            paint.alpha = 255
        }
        drawText(0, 235, museIn)
        drawText(235, lockup.height, roomIn)
    }
}

fun logoSplashOverlay(ctx: Context, onDone: () -> Unit): View {
    val root = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setBackgroundColor(0xFF000000.toInt())
        isClickable = true
    }
    val logo = LogoSplashView(ctx).apply {
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
        )
    }
    root.addView(logo)
    var finished = false
    fun finish() {
        if (finished) return
        finished = true
        root.animate().alpha(0f).setDuration(180).withEndAction { onDone() }.start()
    }
    root.setOnClickListener { finish() }
    val animator = android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
        duration = 1500
        interpolator = android.view.animation.DecelerateInterpolator()
        addUpdateListener { logo.progress = it.animatedValue as Float }
    }
    root.post {
        animator.start()
        root.postDelayed({ finish() }, 1900)
    }
    return root
}
