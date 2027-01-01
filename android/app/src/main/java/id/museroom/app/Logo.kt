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
 * Animasi pembuka dari piksel logo asli: pintu asli muncul, daun pintu
 * (crop wilayah daun dari berkas asli itu sendiri) membuka ke engsel
 * kiri dengan cahaya celah, lalu lockup asli ada teks memudar masuk
 * sampai frame akhir persis logo sebenarnya. ~1,2 detik, ketuk lewati,
 * hanya buka dingin ke beranda.
 */
class LogoSplashView(ctx: Context) : View(ctx) {
    var progress: Float = 0f
        set(v) { field = v.coerceIn(0f, 1f); invalidate() }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        canvas.drawColor(0xFF000000.toInt())
        val door = LogoAssets.door(context) ?: return
        val lockup = LogoAssets.lockup(context)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

        // Pintu asli di tengah-kanan, ukuran akhir lockup.
        val doorSize = minOf(w * 0.52f, h * 0.62f)
        val dx = w / 2f - doorSize * 0.08f
        val dy = (h - doorSize) / 2f
        val doorRect = RectF(dx, dy, dx + doorSize, dy + doorSize)

        val open = (progress / 0.55f).coerceIn(0f, 1f)
        val textIn = ((progress - 0.45f) / 0.55f).coerceIn(0f, 1f)

        // Cahaya celah emas di balik daun yang membuka.
        if (open > 0f && textIn < 1f) {
            paint.color = Palette.GOLD
            paint.alpha = (150 * open * (1f - textIn)).toInt()
            val gx = dx + doorSize * 0.30f
            canvas.drawRect(
                RectF(gx, dy + doorSize * 0.24f, gx + doorSize * 0.20f * open, dy + doorSize * 0.80f),
                paint
            )
            paint.alpha = 255
        }

        // Bingkai: berkas pintu asli utuh.
        paint.alpha = (255 * (1f - textIn)).toInt()
        canvas.drawBitmap(door, null, doorRect, paint)

        // Daun: crop wilayah daun hitam dari piksel asli (x 0,29-0,52),
        // diskala mendatar dari engsel kiri: tertutup menutupi cahaya,
        // membuka sampai skala 1 = persis logo asli.
        if (textIn < 1f) {
            val leafSrc = Rect(
                (door.width * 0.29f).toInt(), 0,
                (door.width * 0.52f).toInt(), door.height
            )
            val hingeX = dx + doorSize * 0.29f
            val leafW = doorSize * 0.23f * (1.85f - 0.85f * open)
            val leafDst = RectF(hingeX, dy, hingeX + leafW, dy + doorSize)
            canvas.drawBitmap(door, leafSrc, leafDst, paint)
        }

        // Frame akhir: lockup asli ada teks, utuh apa adanya.
        if (lockup != null && textIn > 0f) {
            val lw = minOf(w * 0.86f, h * 1.15f)
            val lh = lw * lockup.height / lockup.width
            val lx = (w - lw) / 2f
            val ly = (h - lh) / 2f
            paint.alpha = (255 * textIn).toInt()
            canvas.drawBitmap(lockup, null, RectF(lx, ly, lx + lw, ly + lh), paint)
            paint.alpha = 255
        }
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
        duration = 1000
        interpolator = android.view.animation.DecelerateInterpolator()
        addUpdateListener { logo.progress = it.animatedValue as Float }
    }
    root.post {
        animator.start()
        root.postDelayed({ finish() }, 1300)
    }
    return root
}
