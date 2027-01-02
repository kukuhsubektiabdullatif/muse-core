package id.museroom.app

import android.app.Application
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ImageView
import android.widget.TextView
import android.view.Gravity

/**
 * Palet MuseRoom dua tema. Terang lembut ala referensi Kukuh (kartu putih
 * membulat, aksen biru Muse, emas identitas kecil) dan gelap graphite-brass
 * lama dipertahankan. Pilihan Terang/Gelap/Ikut HP disimpan di prefs "ui";
 * Palette.init dipanggil tiap Activity sebelum view dibuat, jadi kepala
 * chat ikut tema tanpa mengubah ukurannya.
 */
object Palette {
    var BG = 0xFF171A1E.toInt()
    var SURFACE = 0xFF1F2329.toInt()
    var SURFACE2 = 0xFF262C34.toInt()
    var TEXT = 0xFFF2EFE9.toInt()
    var MUTED = 0xFFA7ADB6.toInt()
    var ACCENT = 0xFF4D84FF.toInt()
    var ON_ACCENT = 0xFFFFFFFF.toInt()
    var GOLD = 0xFFE8B34B.toInt()
    var DANGER = 0xFFE0655A.toInt()
    var OK = 0xFF7BC47F.toInt()
    var STROKE = 0xFF333B46.toInt()
    var SELECTED_BG = 0xFF26324A.toInt()
    var PILL = 0xFFF2EFE9.toInt()
    var ON_PILL = 0xFF141A26.toInt()
    var light = false

    fun mode(ctx: Context): String =
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE)
            .getString("theme", "system") ?: "system"

    fun setMode(ctx: Context, mode: String) {
        ctx.getSharedPreferences("ui", Context.MODE_PRIVATE)
            .edit().putString("theme", mode).apply()
        init(ctx)
    }

    fun init(ctx: Context) {
        val night = (ctx.resources.configuration.uiMode and
            android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
            android.content.res.Configuration.UI_MODE_NIGHT_YES
        light = when (mode(ctx)) {
            "light" -> true
            "dark" -> false
            else -> !night
        }
        if (light) {
            BG = 0xFFF4F6FB.toInt(); SURFACE = 0xFFFFFFFF.toInt()
            SURFACE2 = 0xFFEAF0FF.toInt(); TEXT = 0xFF141A26.toInt()
            MUTED = 0xFF5F6B7D.toInt(); ACCENT = 0xFF2E6BFF.toInt()
            ON_ACCENT = 0xFFFFFFFF.toInt(); GOLD = 0xFFC98A1B.toInt()
            DANGER = 0xFFD64541.toInt(); OK = 0xFF2E9E5B.toInt()
            STROKE = 0xFFE1E7F2.toInt(); SELECTED_BG = 0xFFE3ECFF.toInt()
            PILL = 0xFF141A26.toInt(); ON_PILL = 0xFFFFFFFF.toInt()
        } else {
            BG = 0xFF171A1E.toInt(); SURFACE = 0xFF1F2329.toInt()
            SURFACE2 = 0xFF262C34.toInt(); TEXT = 0xFFF2EFE9.toInt()
            MUTED = 0xFFA7ADB6.toInt(); ACCENT = 0xFF4D84FF.toInt()
            ON_ACCENT = 0xFFFFFFFF.toInt(); GOLD = 0xFFE8B34B.toInt()
            DANGER = 0xFFE0655A.toInt(); OK = 0xFF7BC47F.toInt()
            STROKE = 0xFF333B46.toInt(); SELECTED_BG = 0xFF26324A.toInt()
            PILL = 0xFFF2EFE9.toInt(); ON_PILL = 0xFF141A26.toInt()
        }
    }
}

fun Context.dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

/** Kartu beranda; [accent] memberi bingkai tipis sewarna jalur
 *  (VPN biru, Proxy oranye, Jaringan HP hijau) tanpa mengubah tata
 *  letak presisi di dalamnya. */
fun card(ctx: Context, accent: Int? = null): LinearLayout = LinearLayout(ctx).apply {
    orientation = LinearLayout.VERTICAL
    elevation = ctx.dp(2).toFloat()
    background = GradientDrawable().apply {
        setColor(Palette.SURFACE)
        cornerRadius = ctx.dp(24).toFloat()
        setStroke(
            ctx.dp(1),
            if (accent == null) Palette.STROKE
            else (accent and 0x00FFFFFF) or 0x59000000
        )
    }
    setPadding(ctx.dp(18), ctx.dp(16), ctx.dp(18), ctx.dp(16))
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
    ).apply { bottomMargin = ctx.dp(12) }
}

fun title(ctx: Context, text: String, size: Float = 20f): TextView = TextView(ctx).apply {
    this.text = text
    textSize = size
    setTextColor(Palette.TEXT)
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
}

fun body(ctx: Context, text: String, muted: Boolean = false, size: Float = 14f): TextView =
    TextView(ctx).apply {
        this.text = text
        textSize = size
        setTextColor(if (muted) Palette.MUTED else Palette.TEXT)
    }

fun accentButton(ctx: Context, text: String, onClick: () -> Unit): Button = Button(ctx).apply {
    this.text = text
    isAllCaps = false
    setTextColor(Palette.ON_PILL)
    textSize = 15f
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    minHeight = ctx.dp(56)
    background = GradientDrawable().apply {
        setColor(Palette.PILL)
        cornerRadius = ctx.dp(28).toFloat()
    }
    setOnClickListener { onClick() }
}

fun ghostButton(ctx: Context, text: String, onClick: () -> Unit): Button = Button(ctx).apply {
    this.text = text
    isAllCaps = false
    setTextColor(Palette.TEXT)
    textSize = 15f
    minHeight = ctx.dp(56)
    background = GradientDrawable().apply {
        setColor(Palette.SURFACE)
        cornerRadius = ctx.dp(28).toFloat()
        setStroke(ctx.dp(1), Palette.STROKE)
    }
    setOnClickListener { onClick() }
}

fun row(ctx: Context): LinearLayout = LinearLayout(ctx).apply {
    orientation = LinearLayout.HORIZONTAL
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
    )
}

fun spacer(ctx: Context, heightDp: Int): View = View(ctx).apply {
    layoutParams = LinearLayout.LayoutParams(1, ctx.dp(heightDp))
}

fun fmtBytes(bytes: Long): String = when {
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> "%.1f KB".format(bytes / 1024.0)
    bytes < 1024L * 1024 * 1024 -> "%.1f MB".format(bytes / (1024.0 * 1024.0))
    else -> "%.2f GB".format(bytes / (1024.0 * 1024.0 * 1024.0))
}

class MuseRoomApp : Application()

/** Avatar inisial lingkaran, pola account switcher premium. */
fun avatar(ctx: Context, name: String, sizeDp: Int = 44): TextView = TextView(ctx).apply {
    text = name.trim().take(1).uppercase().ifBlank { "?" }
    textSize = 18f
    gravity = Gravity.CENTER
    setTextColor(Palette.ON_ACCENT)
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    background = GradientDrawable().apply {
        shape = GradientDrawable.OVAL
        setColor(Palette.ACCENT)
    }
    layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
}

/** Tombol ikon/teks kecil untuk menu sekunder, target sentuh tetap besar. */
fun iconButton(ctx: Context, text: String, desc: String, onClick: () -> Unit): Button =
    Button(ctx).apply {
        this.text = text
        contentDescription = desc
        isAllCaps = false
        textSize = 18f
        setTextColor(Palette.TEXT)
        background = GradientDrawable().apply {
            setColor(Palette.SURFACE2)
            cornerRadius = ctx.dp(16).toFloat()
        }
        minWidth = ctx.dp(48)
        minHeight = ctx.dp(48)
        setOnClickListener { onClick() }
    }

/** Tombol ikon kecil transparan untuk kepala chat sempit. */
fun smallIconButton(ctx: Context, text: String, desc: String, onClick: () -> Unit): Button =
    Button(ctx).apply {
        this.text = text
        contentDescription = desc
        isAllCaps = false
        textSize = 17f
        setTextColor(Palette.TEXT)
        background = null
        minWidth = ctx.dp(40); minHeight = ctx.dp(40)
        setPadding(0,0,0,0)
        layoutParams = LinearLayout.LayoutParams(ctx.dp(40), ctx.dp(40))
        setOnClickListener { onClick() }
    }

/** Judul bagian gaya premium: kapital kecil renggang dengan garis
 *  aksen emas tipis di kirinya. */
fun sectionTitle(ctx: Context, text: String): View =
    LinearLayout(ctx).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        addView(View(ctx).apply {
            background = GradientDrawable().apply {
                setColor(Palette.GOLD)
                cornerRadius = ctx.dp(2).toFloat()
            }
            layoutParams = LinearLayout.LayoutParams(ctx.dp(3), ctx.dp(14))
                .apply { rightMargin = ctx.dp(8) }
        })
        addView(TextView(ctx).apply {
            this.text = text.uppercase()
            textSize = 12f
            letterSpacing = 0.18f
            setTextColor(Palette.MUTED)
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        })
    }

/** Garis pemisah tipis gradasi emas ke biru Muse. */
fun accentDivider(ctx: Context): View = View(ctx).apply {
    background = GradientDrawable(
        GradientDrawable.Orientation.LEFT_RIGHT,
        intArrayOf(
            (Palette.GOLD and 0x00FFFFFF) or 0x80000000.toInt(),
            (Palette.ACCENT and 0x00FFFFFF) or 0x80000000.toInt(),
            (Palette.ACCENT and 0x00FFFFFF)
        )
    ).apply { cornerRadius = ctx.dp(1).toFloat() }
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.MATCH_PARENT, ctx.dp(2)
    )
}

/**
 * Avatar akun Muse itu sendiri (cache hasil tangkapan halamannya atau
 * pilihan galeri) dengan ring warna per akun. Bila belum ada, fallback
 * ikon pintu MuseRoom. seed = id akun.
 */
fun museAvatar(ctx: Context, seed: String, sizeDp: Int = 40): ImageView {
    val rings = listOf(Palette.ACCENT, Palette.OK, 0xFF6FA8DC.toInt(), 0xFFC58BD6.toInt(), Palette.DANGER)
    val ring = rings[Math.floorMod(seed.hashCode(), rings.size)]
    return ImageView(ctx).apply {
        val cached = Avatar.load(ctx, seed)
        if (cached != null) setImageBitmap(cached)
        else setImageResource(R.mipmap.ic_launcher)
        scaleType = ImageView.ScaleType.CENTER_CROP
        background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(0xFF000000.toInt())
            setStroke(ctx.dp(2), ring)
        }
        clipToOutline = true
        outlineProvider = object : android.view.ViewOutlineProvider() {
            override fun getOutline(view: View, outline: android.graphics.Outline) {
                outline.setOval(0, 0, view.width, view.height)
            }
        }
        layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
    }
}

/** Satu opsi di dialog pilihan: judul, keterangan kecil, tanda terpilih. */
data class DialogOption(
    val label: String,
    val detail: String = "",
    val selected: Boolean = false,
    val danger: Boolean = false
)

/**
 * Dialog pilihan konsisten MuseRoom: tiap opsi kotak berwarna sendiri
 * dengan garis tepi, spasi antar opsi, opsi terpilih berbingkai aksen
 * dan tanda centang. Mengganti daftar polos bawaan yang opsi-opsinya
 * menempel tanpa pemisah.
 */
fun optionDialog(
    ctx: Context,
    titleText: String,
    options: List<DialogOption>,
    onCancel: (() -> Unit)? = null,
    onPick: (Int) -> Unit
) {
    val box = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(ctx.dp(20), ctx.dp(14), ctx.dp(20), ctx.dp(6))
    }
    lateinit var dialog: android.app.AlertDialog
    options.forEachIndexed { index, opt ->
        val item = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            isClickable = true
            isFocusable = true
            background = GradientDrawable().apply {
                cornerRadius = ctx.dp(18).toFloat()
                setColor(if (opt.selected) Palette.SELECTED_BG else Palette.SURFACE2)
                setStroke(
                    ctx.dp(if (opt.selected) 2 else 1),
                    when {
                        opt.selected -> Palette.ACCENT
                        opt.danger -> Palette.DANGER
                        else -> (Palette.ACCENT and 0x00FFFFFF) or 0x33000000
                    }
                )
            }
            setPadding(ctx.dp(18), ctx.dp(16), ctx.dp(18), ctx.dp(16))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = ctx.dp(10) }
            setOnClickListener {
                dialog.dismiss()
                onPick(index)
            }
        }
        val texts = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f
            )
        }
        texts.addView(TextView(ctx).apply {
            text = opt.label
            textSize = 16f
            setTextColor(if (opt.danger) Palette.DANGER else Palette.TEXT)
            if (opt.selected) typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        })
        if (opt.detail.isNotBlank()) {
            texts.addView(TextView(ctx).apply {
                text = opt.detail
                textSize = 13f
                setTextColor(if (opt.selected) Palette.ACCENT else Palette.MUTED)
                setPadding(0, ctx.dp(3), 0, 0)
            })
        }
        item.addView(texts)
        if (opt.selected) {
            item.addView(TextView(ctx).apply {
                text = "✓"
                textSize = 20f
                setTextColor(Palette.ACCENT)
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                setPadding(ctx.dp(10), 0, 0, 0)
            })
        }
        box.addView(item)
    }
    val scroll = android.widget.ScrollView(ctx).apply { addView(box) }
    dialog = android.app.AlertDialog.Builder(ctx)
        .setTitle(titleText)
        .setView(scroll)
        .setNegativeButton("Batal") { _, _ -> onCancel?.invoke() }
        .setOnCancelListener { onCancel?.invoke() }
        .create()
    dialog.show()
}

/** Chip jalur/status kecil berwarna lembut di kartu akun. */
fun chip(ctx: Context, text: String, color: Int): TextView = TextView(ctx).apply {
    this.text = text
    textSize = 12f
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    setTextColor(color)
    setPadding(ctx.dp(10), ctx.dp(4), ctx.dp(10), ctx.dp(4))
    background = GradientDrawable().apply {
        cornerRadius = ctx.dp(12).toFloat()
        setColor(Palette.SURFACE2)
        setStroke(ctx.dp(1), Palette.STROKE)
    }
    layoutParams = LinearLayout.LayoutParams(
        ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
    )
}

/**
 * Maskot pintu MuseRoom lucu digambar Canvas (tanpa aset biner/library):
 * badan pintu membulat biru lembut, wajah senyum, cahaya emas dari celah
 * pintu. [open] 0..1 membuka daun pintu; dipakai animasi pembuka dan
 * beranda kosong.
 */
class DoorMascotView(ctx: Context) : View(ctx) {
    var open: Float = 0.35f
        set(v) { field = v.coerceIn(0f, 1f); invalidate() }

    override fun onDraw(canvas: android.graphics.Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        val cx = w / 2f
        val bw = w * 0.52f; val bh = h * 0.72f
        val left = cx - bw / 2f; val top = h * 0.10f
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        // cahaya emas dari dalam ruangan
        paint.color = Palette.GOLD
        paint.alpha = (60 + 140 * open).toInt()
        canvas.drawOval(cx - bw * 0.75f, top + bh * 0.15f, cx + bw * 0.75f, top + bh * 1.02f, paint)
        paint.alpha = 255
        // badan pintu
        paint.color = Palette.ACCENT
        val body = android.graphics.RectF(left, top, left + bw, top + bh)
        canvas.drawRoundRect(body, bw * 0.28f, bw * 0.28f, paint)
        // daun pintu membuka ke kiri
        val doorW = bw * (0.78f - 0.55f * open)
        paint.color = if (Palette.light) 0xFF1D4FD1.toInt() else 0xFF2E6BFF.toInt()
        val door = android.graphics.RectF(left + bw * 0.11f, top + bh * 0.08f,
            left + bw * 0.11f + doorW, top + bh * 0.92f)
        canvas.drawRoundRect(door, bw * 0.18f, bw * 0.18f, paint)
        // wajah senyum di daun pintu
        paint.color = 0xFFFFFFFF.toInt()
        val eyeY = top + bh * 0.40f
        val eyeDx = doorW * 0.20f
        val doorCx = door.left + doorW / 2f
        canvas.drawCircle(doorCx - eyeDx, eyeY, bw * 0.045f, paint)
        canvas.drawCircle(doorCx + eyeDx, eyeY, bw * 0.045f, paint)
        paint.style = android.graphics.Paint.Style.STROKE
        paint.strokeWidth = bw * 0.035f
        paint.strokeCap = android.graphics.Paint.Cap.ROUND
        canvas.drawArc(android.graphics.RectF(doorCx - eyeDx, eyeY + bh * 0.02f,
            doorCx + eyeDx, eyeY + bh * 0.16f), 15f, 150f, false, paint)
        paint.style = android.graphics.Paint.Style.FILL
        // gagang emas
        paint.color = Palette.GOLD
        canvas.drawCircle(door.right - bw * 0.07f, top + bh * 0.55f, bw * 0.05f, paint)
        // kaki kecil
        paint.color = Palette.TEXT
        canvas.drawRoundRect(android.graphics.RectF(cx - bw * 0.34f, top + bh, cx - bw * 0.10f, top + bh + h * 0.05f), h * 0.025f, h * 0.025f, paint)
        canvas.drawRoundRect(android.graphics.RectF(cx + bw * 0.10f, top + bh, cx + bw * 0.34f, top + bh + h * 0.05f), h * 0.025f, h * 0.025f, paint)
    }
}

fun mascot(ctx: Context, sizeDp: Int = 120): DoorMascotView = DoorMascotView(ctx).apply {
    layoutParams = LinearLayout.LayoutParams(ctx.dp(sizeDp), ctx.dp(sizeDp))
        .apply { gravity = Gravity.CENTER_HORIZONTAL }
    contentDescription = "Maskot pintu MuseRoom"
}

/**
 * Animasi pembuka MuseRoom: maskot pintu membuka dengan cahaya emas,
 * nama muncul, maks ~1,1 detik, ketuk untuk lewati. Hanya dipasang saat
 * buka dingin ke beranda; kembali-ke-chat tidak pernah ditunda animasi.
 */
fun splashOverlay(ctx: Context, onDone: () -> Unit): View {
    val root = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setBackgroundColor(Palette.BG)
        isClickable = true
    }
    val door = mascot(ctx, 170).apply { open = 0f }
    root.addView(door)
    val name = title(ctx, "MuseRoom", 32f).apply {
        gravity = Gravity.CENTER
        alpha = 0f
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = ctx.dp(10) }
    }
    root.addView(name)
    root.addView(body(ctx, "Satu akun, satu ruangan.", muted = true, size = 14f).apply {
        gravity = Gravity.CENTER
        layoutParams = LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
        ).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = ctx.dp(4) }
    })
    var finished = false
    fun finish() {
        if (finished) return
        finished = true
        root.animate().alpha(0f).setDuration(180).withEndAction { onDone() }.start()
    }
    root.setOnClickListener { finish() }
    val animator = android.animation.ValueAnimator.ofFloat(0f, 1f).apply {
        duration = 850
        interpolator = android.view.animation.DecelerateInterpolator()
        addUpdateListener { door.open = it.animatedValue as Float }
    }
    root.post {
        animator.start()
        name.animate().alpha(1f).setStartDelay(300).setDuration(400).start()
        root.postDelayed({ finish() }, 1150)
    }
    return root
}

/**
 * Tombol tambah kecil premium: persegi panjang rounded, teks ringkas,
 * tidak memenuhi layar. Dipakai +Akun/+Proxy/+VPN di beranda.
 */
fun premiumAddButton(
    ctx: Context, text: String, primary: Boolean = false, onClick: () -> Unit
): Button = Button(ctx).apply {
    this.text = text
    isAllCaps = false
    textSize = 13.5f
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    setTextColor(if (primary) Palette.ON_PILL else Palette.TEXT)
    minHeight = ctx.dp(40)
    minimumHeight = ctx.dp(40)
    setPadding(ctx.dp(10), 0, ctx.dp(10), 0)
    background = GradientDrawable().apply {
        setColor(if (primary) Palette.PILL else Palette.SURFACE2)
        cornerRadius = ctx.dp(14).toFloat()
        if (!primary) setStroke(ctx.dp(1), Palette.STROKE)
    }
    setOnClickListener { onClick() }
}

/** Label status dalam kolom pill rounded (Tidur/Bangun/Sedang bekerja…). */
fun statusPill(ctx: Context, text: String, color: Int): TextView = TextView(ctx).apply {
    this.text = text
    textSize = 13f
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    setTextColor(color)
    gravity = android.view.Gravity.CENTER
    maxLines = 1
    ellipsize = android.text.TextUtils.TruncateAt.END
    setPadding(ctx.dp(10), ctx.dp(3), ctx.dp(10), ctx.dp(3))
    background = GradientDrawable().apply {
        cornerRadius = ctx.dp(999).toFloat()
        setColor((color and 0x00FFFFFF) or 0x26000000)
        setStroke(ctx.dp(1), (color and 0x00FFFFFF) or 0x66000000)
    }
}

/** Ikon garis menu lampiran, digambar Canvas meniru ikon aplikasi Muse. */
class AttachmentIconView(ctx: Context, private val kind: String) : View(ctx) {
    override fun onDraw(canvas: android.graphics.Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat(); val h = height.toFloat()
        val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
            color = Palette.TEXT
            style = android.graphics.Paint.Style.STROKE
            strokeWidth = w * 0.07f
            strokeCap = android.graphics.Paint.Cap.ROUND
            strokeJoin = android.graphics.Paint.Join.ROUND
        }
        fun r(l: Float, t: Float, rr: Float, b: Float, rad: Float) =
            canvas.drawRoundRect(android.graphics.RectF(w*l, h*t, w*rr, h*b), w*rad, w*rad, p)
        when (kind) {
            "camera" -> {
                r(0.08f, 0.30f, 0.92f, 0.82f, 0.12f)
                canvas.drawLine(w*0.34f, h*0.30f, w*0.42f, h*0.18f, p)
                canvas.drawLine(w*0.42f, h*0.18f, w*0.58f, h*0.18f, p)
                canvas.drawLine(w*0.58f, h*0.18f, w*0.66f, h*0.30f, p)
                canvas.drawCircle(w*0.50f, h*0.56f, w*0.16f, p)
            }
            "photo" -> {
                r(0.10f, 0.16f, 0.90f, 0.84f, 0.14f)
                canvas.drawCircle(w*0.34f, h*0.38f, w*0.07f, p)
                val path = android.graphics.Path().apply {
                    moveTo(w*0.14f, h*0.78f); lineTo(w*0.42f, h*0.52f)
                    lineTo(w*0.58f, h*0.66f); lineTo(w*0.70f, h*0.56f)
                    lineTo(w*0.86f, h*0.78f)
                }
                canvas.drawPath(path, p)
            }
            "video" -> {
                canvas.drawCircle(w*0.50f, h*0.50f, w*0.40f, p)
                val path = android.graphics.Path().apply {
                    moveTo(w*0.42f, h*0.34f); lineTo(w*0.68f, h*0.50f)
                    lineTo(w*0.42f, h*0.66f); close()
                }
                canvas.drawPath(path, p)
            }
            else -> { // paperclip / file
                val path = android.graphics.Path().apply {
                    moveTo(w*0.68f, h*0.78f)
                    lineTo(w*0.34f, h*0.44f)
                    arcTo(android.graphics.RectF(w*0.20f, h*0.16f, w*0.62f, h*0.58f), 135f, 180f)
                    lineTo(w*0.66f, h*0.62f)
                    arcTo(android.graphics.RectF(w*0.48f, h*0.44f, w*0.80f, h*0.76f), 45f, 180f)
                }
                canvas.drawPath(path, p)
            }
        }
    }
}

data class PopupItem(val label: String, val icon: String)

/**
 * Popup dropdown kecil melayang di kiri bawah dekat tombol +,
 * meniru menu lampiran aplikasi Muse asli (bukan dialog besar).
 * Menu + itu UI native aplikasi Muse, bukan bagian halaman web,
 * jadi tidak bisa diaktifkan dari WebView; tampilannya ditiru di sini.
 * Ketuk di luar / Back = batal (onCancel), pilihan = onPick.
 */
fun attachmentPopup(
    ctx: Context,
    anchor: View,
    items: List<PopupItem>,
    onCancel: () -> Unit,
    onPick: (Int) -> Unit
) {
    var picked = false
    val box = LinearLayout(ctx).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(ctx.dp(8), ctx.dp(8), ctx.dp(8), ctx.dp(8))
        background = GradientDrawable().apply {
            setColor(Palette.SURFACE)
            cornerRadius = ctx.dp(24).toFloat()
            setStroke(ctx.dp(1), (Palette.ACCENT and 0x00FFFFFF) or 0x4D000000)
        }
        elevation = ctx.dp(12).toFloat()
    }
    val popup = android.widget.PopupWindow(
        box, ctx.dp(228), ViewGroup.LayoutParams.WRAP_CONTENT, true
    ).apply {
        isOutsideTouchable = true
        setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        elevation = ctx.dp(12).toFloat()
        setOnDismissListener { if (!picked) onCancel() }
    }
    items.forEachIndexed { index, item ->
        val rowView = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            isClickable = true
            isFocusable = true
            val ripple = android.util.TypedValue()
            ctx.theme.resolveAttribute(
                android.R.attr.selectableItemBackground, ripple, true)
            setBackgroundResource(ripple.resourceId)
            setPadding(ctx.dp(14), ctx.dp(13), ctx.dp(14), ctx.dp(13))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
            contentDescription = item.label
            setOnClickListener {
                picked = true
                popup.dismiss()
                onPick(index)
            }
        }
        rowView.addView(AttachmentIconView(ctx, item.icon).apply {
            layoutParams = LinearLayout.LayoutParams(ctx.dp(26), ctx.dp(26))
        })
        rowView.addView(TextView(ctx).apply {
            text = item.label
            textSize = 16f
            setTextColor(Palette.TEXT)
            setPadding(ctx.dp(16), 0, 0, 0)
        })
        box.addView(rowView)
    }
    // Melayang di kiri bawah, di atas kotak chat tempat tombol + berada.
    popup.showAtLocation(
        anchor, Gravity.BOTTOM or Gravity.START, ctx.dp(12), ctx.dp(104)
    )
    box.pivotX = 0f
    box.pivotY = box.height.toFloat()
    box.alpha = 0f
    box.scaleX = 0.92f; box.scaleY = 0.92f
    box.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(160)
        .setInterpolator(android.view.animation.DecelerateInterpolator()).start()
}
