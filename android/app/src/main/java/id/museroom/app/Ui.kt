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

/** Palet graphite-brass Satu Fokus, sederhana tapi modern. */
object Palette {
    const val BG = 0xFF171A1E.toInt()
    const val SURFACE = 0xFF1F2329.toInt()
    const val SURFACE2 = 0xFF262C34.toInt()
    const val TEXT = 0xFFF2EFE9.toInt()
    const val MUTED = 0xFFA7ADB6.toInt()
    const val ACCENT = 0xFFE8B34B.toInt()
    const val ON_ACCENT = 0xFF1B1608.toInt()
    const val DANGER = 0xFFE0655A.toInt()
    const val OK = 0xFF7BC47F.toInt()
}

fun Context.dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

fun card(ctx: Context): LinearLayout = LinearLayout(ctx).apply {
    orientation = LinearLayout.VERTICAL
    background = GradientDrawable().apply {
        setColor(Palette.SURFACE)
        cornerRadius = ctx.dp(16).toFloat()
        setStroke(ctx.dp(1), Palette.SURFACE2)
    }
    setPadding(ctx.dp(16), ctx.dp(14), ctx.dp(16), ctx.dp(14))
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
    setTextColor(Palette.ON_ACCENT)
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    background = GradientDrawable().apply {
        setColor(Palette.ACCENT)
        cornerRadius = ctx.dp(12).toFloat()
    }
    setOnClickListener { onClick() }
}

fun ghostButton(ctx: Context, text: String, onClick: () -> Unit): Button = Button(ctx).apply {
    this.text = text
    isAllCaps = false
    setTextColor(Palette.TEXT)
    background = GradientDrawable().apply {
        setColor(Palette.SURFACE2)
        cornerRadius = ctx.dp(12).toFloat()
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
            cornerRadius = ctx.dp(12).toFloat()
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

/** Judul bagian gaya premium: kapital kecil renggang. */
fun sectionTitle(ctx: Context, text: String): TextView = TextView(ctx).apply {
    this.text = text.uppercase()
    textSize = 12f
    letterSpacing = 0.18f
    setTextColor(Palette.MUTED)
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
}

/** Avatar Muse bawaan aplikasi (ikon pintu MuseRoom) dengan ring warna per akun. */
fun museAvatar(ctx: Context, seed: String, sizeDp: Int = 40): ImageView {
    val rings = listOf(Palette.ACCENT, Palette.OK, 0xFF6FA8DC.toInt(), 0xFFC58BD6.toInt(), Palette.DANGER)
    val ring = rings[Math.floorMod(seed.hashCode(), rings.size)]
    return ImageView(ctx).apply {
        setImageResource(R.mipmap.ic_launcher)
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
                cornerRadius = ctx.dp(14).toFloat()
                setColor(if (opt.selected) 0xFF3A3220.toInt() else Palette.SURFACE2)
                setStroke(
                    ctx.dp(if (opt.selected) 2 else 1),
                    when {
                        opt.selected -> Palette.ACCENT
                        opt.danger -> Palette.DANGER
                        else -> 0xFF3A424D.toInt()
                    }
                )
            }
            setPadding(ctx.dp(16), ctx.dp(14), ctx.dp(16), ctx.dp(14))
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
        .setNegativeButton("Batal", null)
        .create()
    dialog.show()
}
