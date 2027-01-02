package id.museroom.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.BitmapFactory
import android.os.Build
import android.os.IBinder

/**
 * Mode Jalan di latar: layanan foreground per proses slot supaya akun
 * bangun tidak dibunuh Android/MIUI di tengah pekerjaan. Satu notifikasi
 * senyap yang sama dipakai semua slot (id tetap, tidak menumpuk):
 * kepentingan rendah, tanpa suara/getar, ikon logo MuseRoom, hanya
 * terlihat di panel notifikasi. Notif persetujuan/selesai/balasan adalah
 * kanal terpisah dan tidak diganggu layanan ini.
 */
abstract class BackgroundService(private val slot: Int) : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!Store.backgroundOn(this)) { stopSelf(); return START_NOT_STICKY }
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26 &&
            nm.getNotificationChannel(CHANNEL) == null
        ) {
            nm.createNotificationChannel(
                NotificationChannel(
                    CHANNEL, "Jalan di latar",
                    NotificationManager.IMPORTANCE_LOW
                ).apply {
                    description = "Menjaga akun bangun tetap bekerja di latar"
                    setSound(null, null)
                    enableVibration(false)
                    setShowBadge(false)
                    lockscreenVisibility = Notification.VISIBILITY_PRIVATE
                }
            )
        }
        val openPi = PendingIntent.getActivity(
            this, NOTIF_ID,
            Intent(this, MainActivity::class.java).addFlags(
                Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT
            ),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val builder = if (Build.VERSION.SDK_INT >= 26) {
            Notification.Builder(this, CHANNEL)
        } else {
            @Suppress("DEPRECATION") Notification.Builder(this)
        }
        builder
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle("MuseRoom berjalan di latar")
            .setContentText("Akun yang bangun dijaga supaya pekerjaannya tidak terjeda.")
            .setContentIntent(openPi)
            .setOngoing(true)
            .setShowWhen(false)
            .setCategory(Notification.CATEGORY_SERVICE)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
        try {
            assets.open("logo_door.png").use { input ->
                BitmapFactory.decodeStream(input)?.let { builder.setLargeIcon(it) }
            }
        } catch (e: Exception) { }
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(
                    NOTIF_ID, builder.build(),
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
                )
            } else {
                startForeground(NOTIF_ID, builder.build())
            }
        } catch (e: Exception) {
            stopSelf()
        }
        return START_STICKY
    }

    companion object {
        const val CHANNEL = "jalan-di-latar"
        const val NOTIF_ID = 11001

        fun serviceClass(slot: Int): Class<*> = when (slot) {
            1 -> Slot1BackgroundService::class.java
            2 -> Slot2BackgroundService::class.java
            3 -> Slot3BackgroundService::class.java
            4 -> Slot4BackgroundService::class.java
            5 -> Slot5BackgroundService::class.java
            6 -> Slot6BackgroundService::class.java
            7 -> Slot7BackgroundService::class.java
            else -> Slot8BackgroundService::class.java
        }

        /** Nyalakan penjaga latar proses slot ini bila switch menyala. */
        fun ensure(ctx: Context, slot: Int) {
            if (!Store.backgroundOn(ctx)) return
            try {
                val intent = Intent(ctx, serviceClass(slot))
                if (Build.VERSION.SDK_INT >= 26) ctx.startForegroundService(intent)
                else ctx.startService(intent)
            } catch (e: Exception) {
                // Latar dibatasi sistem: akun tetap jalan seperti sebelumnya.
            }
        }

        fun stop(ctx: Context, slot: Int) {
            try { ctx.stopService(Intent(ctx, serviceClass(slot))) } catch (e: Exception) { }
        }
    }
}

class Slot1BackgroundService : BackgroundService(1)
class Slot2BackgroundService : BackgroundService(2)
class Slot3BackgroundService : BackgroundService(3)
class Slot4BackgroundService : BackgroundService(4)
class Slot5BackgroundService : BackgroundService(5)
class Slot6BackgroundService : BackgroundService(6)
class Slot7BackgroundService : BackgroundService(7)
class Slot8BackgroundService : BackgroundService(8)
