package id.museroom.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Notifikasi persetujuan per akun. Akun yang bangun memantau halaman
 * chatnya; kartu persetujuan terdeteksi -> notif expandable berisi detail
 * tindakan (ringkasan saat tertutup, detail total saat diperluas, bisa
 * disembunyikan/ditampilkan seperti notif umumnya) dengan aksi langsung
 * Izinkan / Selalu izinkan / Tolak dari bar notifikasi, tanpa buka chat.
 *
 * Keamanan: detail wajib tampil di notif sebelum Izinkan; "Selalu
 * izinkan" hanya berlaku untuk jenis persetujuan yang sama (tanda tangan
 * judul+jenis tindakan); semua keputusan dicatat di log.
 */
object Approvals {
    const val ACTION_DECIDE = "id.museroom.app.APPROVAL_DECIDE"
    const val EXTRA_ACCOUNT_ID = "accountId"
    const val EXTRA_ACCOUNT_NAME = "accountName"
    const val EXTRA_SLOT = "slot"
    const val EXTRA_DECISION = "decision"
    const val EXTRA_APPROVAL_ID = "approvalId"
    const val EXTRA_KIND = "kind"
    const val EXTRA_DETAIL = "detail"
    const val DECIDE_ALLOW = "allow"
    const val DECIDE_ALWAYS = "always"
    const val DECIDE_DENY = "deny"

    /** Instance AccountActivity yang hidup per slot, untuk menekan tombol halaman. */
    val liveInstances = mutableMapOf<Int, AccountActivity>()

    fun channelId(accountId: String) = "persetujuan-$accountId"
    fun notificationId(accountId: String, approvalId: String) =
        7000 + Math.floorMod((accountId + approvalId).hashCode(), 2000)

    fun ensureChannel(ctx: Context, accountId: String, accountName: String) {
        if (Build.VERSION.SDK_INT < 26) return
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (nm.getNotificationChannel(channelId(accountId)) == null) {
            nm.createNotificationChannel(
                NotificationChannel(
                    channelId(accountId),
                    "Persetujuan $accountName",
                    NotificationManager.IMPORTANCE_HIGH
                ).apply {
                    description = "Akun $accountName butuh persetujuan"
                    lockscreenVisibility = Notification.VISIBILITY_PRIVATE
                }
            )
        }
    }

    /**
     * Notif persetujuan: tertutup = ringkasan satu baris; diperluas
     * (panah/gulir notif) = detail total tindakan. Tiga aksi langsung.
     */
    fun notifyApproval(
        ctx: Context, slot: Int, accountId: String, accountName: String,
        approvalId: String, kind: String, title: String, detail: String
    ) {
        ensureChannel(ctx, accountId, accountName)
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val summary = detail.lineSequence().firstOrNull { it.isNotBlank() }?.take(120)
            ?: title
        val openIntent = Intent(ctx, slotClass(slot)).apply {
            putExtra(AccountActivity.EXTRA_ACCOUNT_ID, accountId)
            putExtra(AccountActivity.EXTRA_ACCOUNT_NAME, accountName)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        }
        val openPi = PendingIntent.getActivity(
            ctx, notificationId(accountId, approvalId), openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        fun actionPi(decision: String, requestOffset: Int): PendingIntent {
            val intent = Intent(ctx, receiverClass(slot)).apply {
                action = ACTION_DECIDE
                putExtra(EXTRA_ACCOUNT_ID, accountId)
                putExtra(EXTRA_ACCOUNT_NAME, accountName)
                putExtra(EXTRA_SLOT, slot)
                putExtra(EXTRA_DECISION, decision)
                putExtra(EXTRA_APPROVAL_ID, approvalId)
                putExtra(EXTRA_KIND, kind)
                putExtra(EXTRA_DETAIL, detail.take(1500))
            }
            return PendingIntent.getBroadcast(
                ctx, notificationId(accountId, approvalId) * 10 + requestOffset, intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        }
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            Notification.Builder(ctx, channelId(accountId))
        } else {
            @Suppress("DEPRECATION") Notification.Builder(ctx)
        }
        val notif = builder
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("$accountName butuh persetujuan")
            .setContentText(summary)
            .setSubText(accountName)
            .setStyle(
                Notification.BigTextStyle()
                    .setBigContentTitle("$accountName butuh persetujuan")
                    .bigText(detail)
                    .setSummaryText("Perluas untuk detail total · ketuk untuk buka chat")
            )
            .setContentIntent(openPi)
            .setAutoCancel(false)
            .setCategory(Notification.CATEGORY_CALL)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .addAction(0, "Izinkan", actionPi(DECIDE_ALLOW, 1))
            .addAction(0, "Selalu izinkan", actionPi(DECIDE_ALWAYS, 2))
            .addAction(0, "Tolak", actionPi(DECIDE_DENY, 3))
            .build()
        try {
            nm.notify(notificationId(accountId, approvalId), notif)
        } catch (e: SecurityException) {
            // Izin notifikasi belum diberikan; kartu tetap menunggu di chat.
        }
    }

    /**
     * Notif selesai kerja per akun: judul "<nama> selesai", ketuk membuka
     * chat akun itu. Kanal sendiri per akun (bisa dimatikan terpisah dari
     * kanal persetujuan di pengaturan Android), kepentingan biasa supaya
     * tidak seberisik persetujuan. Satu id tetap per akun: notif selesai
     * berikutnya menimpa yang lama, tidak menumpuk.
     */
    fun notifyDone(
        ctx: Context, slot: Int, accountId: String, accountName: String,
        detail: String = ""
    ) {
        val channel = "selesai-$accountId"
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(channel) == null) {
            nm.createNotificationChannel(
                NotificationChannel(
                    channel,
                    "Selesai $accountName",
                    NotificationManager.IMPORTANCE_DEFAULT
                ).apply {
                    description = "Akun $accountName selesai bekerja"
                    lockscreenVisibility = Notification.VISIBILITY_PRIVATE
                }
            )
        }
        val notifId = 12000 + Math.floorMod(accountId.hashCode(), 2000)
        val openIntent = Intent(ctx, slotClass(slot)).apply {
            putExtra(AccountActivity.EXTRA_ACCOUNT_ID, accountId)
            putExtra(AccountActivity.EXTRA_ACCOUNT_NAME, accountName)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        }
        val openPi = PendingIntent.getActivity(
            ctx, notifId, openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            Notification.Builder(ctx, channel)
        } else {
            @Suppress("DEPRECATION") Notification.Builder(ctx)
        }
        try {
            nm.notify(
                notifId,
                builder
                    .setSmallIcon(R.mipmap.ic_launcher)
                    .setContentTitle("$accountName selesai")
                    .setContentText(
                        detail.lineSequence().firstOrNull { it.isNotBlank() }
                            ?.take(120) ?: "Ketuk untuk membuka chat $accountName."
                    )
                    .setStyle(
                        Notification.BigTextStyle()
                            .setBigContentTitle("$accountName selesai")
                            .bigText(
                                detail.ifBlank {
                                    "Pekerjaan $accountName selesai. " +
                                        "Ketuk untuk membuka chatnya."
                                }
                            )
                            .setSummaryText("Perluas untuk detail · ketuk untuk buka chat")
                    )
                    .setSubText(accountName)
                    .setContentIntent(openPi)
                    .setAutoCancel(true)
                    .setVisibility(Notification.VISIBILITY_PRIVATE)
                    .build()
            )
        } catch (e: SecurityException) {
            // Izin notifikasi belum diberikan; hasil tetap menunggu di chat.
        }
    }

    /**
     * Balasan belum terbaca per akun: ringkasan tertutup, detail balasan
     * saat diperluas/digulir (hide and seek), bisa digeser hilang,
     * ketuk membuka chat. Kanal dan id sama dengan notif selesai akun
     * itu supaya tidak menumpuk; persetujuan kanal terpisah.
     */
    fun notifyReply(
        ctx: Context, slot: Int, accountId: String, accountName: String,
        detail: String
    ) {
        val channel = "selesai-$accountId"
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(channel) == null) {
            nm.createNotificationChannel(
                NotificationChannel(
                    channel, "Selesai $accountName",
                    NotificationManager.IMPORTANCE_DEFAULT
                ).apply {
                    description = "Akun $accountName selesai bekerja"
                    lockscreenVisibility = Notification.VISIBILITY_PRIVATE
                }
            )
        }
        val notifId = 12000 + Math.floorMod(accountId.hashCode(), 2000)
        val openPi = PendingIntent.getActivity(
            ctx, notifId,
            Intent(ctx, slotClass(slot)).apply {
                putExtra(AccountActivity.EXTRA_ACCOUNT_ID, accountId)
                putExtra(AccountActivity.EXTRA_ACCOUNT_NAME, accountName)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or
                    Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            Notification.Builder(ctx, channel)
        } else {
            @Suppress("DEPRECATION") Notification.Builder(ctx)
        }
        try {
            nm.notify(
                notifId,
                builder
                    .setSmallIcon(R.mipmap.ic_launcher)
                    .setContentTitle("$accountName membalas")
                    .setContentText(
                        detail.lineSequence().firstOrNull { it.isNotBlank() }
                            ?.take(120) ?: "Ada balasan belum terbaca."
                    )
                    .setSubText(accountName)
                    .setStyle(
                        Notification.BigTextStyle()
                            .setBigContentTitle("$accountName membalas")
                            .bigText(detail)
                            .setSummaryText("Perluas untuk detail · ketuk untuk buka chat")
                    )
                    .setContentIntent(openPi)
                    .setAutoCancel(true)
                    .setVisibility(Notification.VISIBILITY_PRIVATE)
                    .build()
            )
        } catch (e: SecurityException) { }
    }

    fun notifyDecisionDone(
        ctx: Context, accountId: String, accountName: String,
        approvalId: String, decisionLabel: String
    ) {
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.cancel(notificationId(accountId, approvalId))
        ensureChannel(ctx, accountId, accountName)
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            Notification.Builder(ctx, channelId(accountId))
        } else {
            @Suppress("DEPRECATION") Notification.Builder(ctx)
        }
        try {
            nm.notify(
                notificationId(accountId, approvalId) + 5000,
                builder
                    .setSmallIcon(R.mipmap.ic_launcher)
                    .setContentTitle("$accountName: $decisionLabel")
                    .setContentText("Keputusan dari notifikasi tercatat di log persetujuan.")
                    .setAutoCancel(true)
                    .build()
            )
        } catch (e: SecurityException) { }
    }

    fun slotClass(slot: Int): Class<*> = when (slot) {
        1 -> Slot1Activity::class.java
        2 -> Slot2Activity::class.java
        3 -> Slot3Activity::class.java
        4 -> Slot4Activity::class.java
        5 -> Slot5Activity::class.java
        6 -> Slot6Activity::class.java
        7 -> Slot7Activity::class.java
        else -> Slot8Activity::class.java
    }

    fun receiverClass(slot: Int): Class<*> = when (slot) {
        1 -> Slot1ApprovalReceiver::class.java
        2 -> Slot2ApprovalReceiver::class.java
        3 -> Slot3ApprovalReceiver::class.java
        4 -> Slot4ApprovalReceiver::class.java
        5 -> Slot5ApprovalReceiver::class.java
        6 -> Slot6ApprovalReceiver::class.java
        7 -> Slot7ApprovalReceiver::class.java
        else -> Slot8ApprovalReceiver::class.java
    }

    // --- Aturan "Selalu izinkan" per jenis yang sama + log keputusan ---
    private fun prefs(ctx: Context) =
        ctx.getSharedPreferences("persetujuan", Context.MODE_PRIVATE)

    fun alwaysAllowed(ctx: Context, accountId: String, kind: String): Boolean =
        prefs(ctx).getBoolean("always:$accountId:$kind", false)

    fun setAlwaysAllowed(ctx: Context, accountId: String, kind: String) {
        prefs(ctx).edit().putBoolean("always:$accountId:$kind", true).apply()
    }

    fun logDecision(
        ctx: Context, accountName: String, decision: String, kind: String, detail: String
    ) {
        val time = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US).format(Date())
        val entry = "$time · $accountName · $decision · jenis $kind · " +
            detail.replace("\n", " ").take(240)
        val old = prefs(ctx).getString("log", "") ?: ""
        val lines = (listOf(entry) + old.lines().filter { it.isNotBlank() }).take(100)
        prefs(ctx).edit().putString("log", lines.joinToString("\n")).apply()
    }

    fun decisionLog(ctx: Context): String =
        prefs(ctx).getString("log", "")?.takeIf { it.isNotBlank() }
            ?: "Belum ada keputusan dari notifikasi."
}

/**
 * Penerima aksi notif di proses slot akun itu. Bila activity akun hidup,
 * tombol halaman ditekan langsung; bila prosesnya mati, akun dibuka dan
 * keputusan diterapkan begitu kartu persetujuan muncul lagi.
 */
abstract class ApprovalReceiver(private val slot: Int) : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Approvals.ACTION_DECIDE) return
        val accountId = intent.getStringExtra(Approvals.EXTRA_ACCOUNT_ID).orEmpty()
        val accountName = intent.getStringExtra(Approvals.EXTRA_ACCOUNT_NAME).orEmpty()
        val decision = intent.getStringExtra(Approvals.EXTRA_DECISION).orEmpty()
        val approvalId = intent.getStringExtra(Approvals.EXTRA_APPROVAL_ID).orEmpty()
        val kind = intent.getStringExtra(Approvals.EXTRA_KIND).orEmpty()
        val detail = intent.getStringExtra(Approvals.EXTRA_DETAIL).orEmpty()
        val label = when (decision) {
            Approvals.DECIDE_ALLOW -> "Diizinkan"
            Approvals.DECIDE_ALWAYS -> "Selalu diizinkan (jenis yang sama)"
            else -> "Ditolak"
        }
        if (decision == Approvals.DECIDE_ALWAYS) {
            Approvals.setAlwaysAllowed(context, accountId, kind)
        }
        Approvals.logDecision(context, accountName, label, kind, detail)
        val live = Approvals.liveInstances[slot]
        if (live != null) {
            live.applyApprovalDecision(approvalId, decision) { ok ->
                if (ok) {
                    Approvals.notifyDecisionDone(context, accountId, accountName, approvalId, label)
                } else {
                    // Kartu sudah berubah: buka chat supaya Kukuh lihat sendiri.
                    openAccount(context, accountId, accountName, decision, approvalId)
                }
            }
        } else {
            openAccount(context, accountId, accountName, decision, approvalId)
        }
    }

    private fun openAccount(
        context: Context, accountId: String, accountName: String,
        decision: String, approvalId: String
    ) {
        context.startActivity(Intent(context, Approvals.slotClass(slot)).apply {
            putExtra(AccountActivity.EXTRA_ACCOUNT_ID, accountId)
            putExtra(AccountActivity.EXTRA_ACCOUNT_NAME, accountName)
            putExtra(Approvals.EXTRA_DECISION, decision)
            putExtra(Approvals.EXTRA_APPROVAL_ID, approvalId)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        })
    }
}

class Slot1ApprovalReceiver : ApprovalReceiver(1)
class Slot2ApprovalReceiver : ApprovalReceiver(2)
class Slot3ApprovalReceiver : ApprovalReceiver(3)
class Slot4ApprovalReceiver : ApprovalReceiver(4)
class Slot5ApprovalReceiver : ApprovalReceiver(5)
class Slot6ApprovalReceiver : ApprovalReceiver(6)
class Slot7ApprovalReceiver : ApprovalReceiver(7)
class Slot8ApprovalReceiver : ApprovalReceiver(8)
