package id.museroom.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout

/**
 * Logo MuseRoom vektor dua lapis, bentuk sama dengan ikon aplikasi
 * sebenarnya (pintu putih di atas hitam): lapis bingkai tetap dan lapis
 * daun pintu yang membuka ke engsel kiri dengan cahaya emas dari celah.
 * [open] 0..1 membuka pintu; [textProgress] 0..1 memunculkan tulisan
 * MUSE ROOM di sebelah kanan pintu, persis lockup logo.
 */
class LogoView(ctx: Context) : View(ctx) {
    var open: Float = 0.35f
        set(v) { field = v.coerceIn(0f, 1f); invalidate() }
    var textProgress: Float = 1f
        set(v) { field = v.coerceIn(0f, 1f); invalidate() }
    var showText: Boolean = true

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        val doorSize = if (showText) minOf(h, w * 0.34f) else minOf(h, w)
        val dx = if (showText) w * 0.04f else (w - doorSize) / 2f
        val dy = (h - doorSize) / 2f
        val s = doorSize
        // Latar hitam membulat seperti ikon aplikasi.
        paint.color = 0xFF000000.toInt()
        canvas.drawRoundRect(RectF(dx, dy, dx + s, dy + s), s * 0.20f, s * 0.20f, paint)
        // Cahaya emas dari celah pintu.
        paint.color = Palette.GOLD
        paint.alpha = (40 + 180 * open).toInt()
        val glow = Path().apply {
            moveTo(dx + s * 0.36f, dy + s * 0.22f)
            lineTo(dx + s * (0.36f + 0.34f * open), dy + s * 0.30f)
            lineTo(dx + s * (0.36f + 0.34f * open), dy + s * 0.80f)
            lineTo(dx + s * 0.36f, dy + s * 0.84f)
            close()
        }
        canvas.drawPath(glow, paint)
        paint.alpha = 255
        // Lapis 1: bingkai pintu putih tetap.
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = s * 0.055f
        paint.strokeCap = Paint.Cap.ROUND
        paint.color = 0xFFFFFFFF.toInt()
        canvas.drawRoundRect(
            RectF(dx + s * 0.30f, dy + s * 0.16f, dx + s * 0.72f, dy + s * 0.86f),
            s * 0.06f, s * 0.06f, paint
        )
        // Lapis 2: daun pintu membuka ke engsel kiri (perspektif menyempit).
        val leafRight = dx + s * (0.68f - 0.30f * open)
        val inset = s * 0.10f * open
        val leaf = Path().apply {
            moveTo(dx + s * 0.34f, dy + s * 0.20f)
            lineTo(leafRight, dy + s * 0.20f + inset)
            lineTo(leafRight, dy + s * 0.82f - inset)
            lineTo(dx + s * 0.34f, dy + s * 0.82f)
            close()
        }
        paint.style = Paint.Style.FILL
        paint.color = 0xFFFFFFFF.toInt()
        canvas.drawPath(leaf, paint)
        // Gagang emas di daun pintu.
        paint.color = Palette.GOLD
        canvas.drawCircle(leafRight - s * 0.055f, dy + s * 0.52f, s * 0.032f, paint)
        // Tulisan MUSE ROOM di sebelah pintu.
        if (showText && textProgress > 0f) {
            paint.color = Palette.TEXT
            paint.alpha = (255 * textProgress).toInt()
            paint.typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            paint.textSize = s * 0.30f
            paint.letterSpacing = 0.04f
            val tx = dx + s + w * 0.045f + (1f - textProgress) * s * 0.18f
            canvas.drawText("MUSE", tx, dy + s * 0.46f, paint)
            paint.color = Palette.GOLD
            paint.alpha = (255 * textProgress).toInt()
            canvas.drawText("ROOM", tx, dy + s * 0.78f, paint)
            paint.alpha = 255
        }
    }
}

fun logoLockup(ctx: Context, heightDp: Int = 56, open: Float = 0.35f): LogoView =
    LogoView(ctx).apply {
        this.open = open
        contentDescription = "Logo MuseRoom"
        layoutParams = LinearLayout.LayoutParams(ctx.dp(heightDp * 3), ctx.dp(heightDp))
    }

fun logoMark(ctx: Context, sizeDp: Int = 44, open: Float = 0.35f): LogoView =
    LogoView(ctx).apply {
        this.open = open
        showText = false
        contentDescription = "Logo MuseRoom"
        layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
    }

/**
 * Animasi pembuka: logo sebenarnya muncul, pintu membuka dengan cahaya
 * emas, tulisan MUSE ROOM muncul di sebelahnya. ~1,2 detik, ketuk lewati,
 * hanya buka dingin ke beranda.
 */
fun logoSplashOverlay(ctx: Context, onDone: () -> Unit): View {
    val root = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setBackgroundColor(Palette.BG)
        isClickable = true
    }
    val logo = LogoView(ctx).apply {
        open = 0f
        textProgress = 0f
        layoutParams = LinearLayout.LayoutParams(ctx.dp(320), ctx.dp(120))
            .apply { gravity = Gravity.CENTER_HORIZONTAL }
    }
    root.addView(logo)
    root.addView(body(ctx, "Satu akun, satu ruangan.", muted = true, size = 14f).apply {
        gravity = Gravity.CENTER
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = ctx.dp(14) }
    })
    var finished = false
    fun finish() {
        if (finished) return
        finished = true
        root.animate().alpha(0f).setDuration(180).withEndAction { onDone() }.start()
    }
    root.setOnClickListener { finish() }
    val animator = android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
        duration = 900
        interpolator = android.view.animation.DecelerateInterpolator()
        addUpdateListener {
            val v = it.animatedValue as Float
            logo.open = v
            logo.textProgress = ((v - 0.35f) / 0.65f).coerceIn(0f, 1f)
        }
    }
    root.post {
        animator.start()
        root.postDelayed({ finish() }, 1250)
    }
    return root
}
