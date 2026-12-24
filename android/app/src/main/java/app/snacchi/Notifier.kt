package app.snacchi

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.provider.Settings
import app.snacchi.workspace.Column

object Notifier {
    const val COLUMN = "column"
    private const val NEW = "new"
    private const val WATCH = "watch"

    /** 新着の通知。押すとそのカラムを開く。カラムごとに 1 つにまとめる */
    fun show(context: Context, column: Column, profile: String?, count: Int) {
        val n = builder(context, NEW, "新着", NotificationManager.IMPORTANCE_DEFAULT)
            .setContentTitle(listOfNotNull(column.site.label, profile).joinToString(" "))
            .setContentText("新着 $count")
            .setContentIntent(open(context, column.id))
            .setAutoCancel(true)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(column.id, 1, n)
    }

    fun cancel(context: Context, columnId: String) =
        context.getSystemService(NotificationManager::class.java).cancel(columnId, 1)

    /** 常駐サービスの通知。OS の決まりで出し、消せるのは利用者だけ。押すと、消す設定を開く */
    fun watching(context: Context): Notification = builder(context, WATCH, "新着の確認", NotificationManager.IMPORTANCE_MIN)
        .setContentTitle("新着を確かめています")
        .setContentText("この表示を消すには、押して「新着の確認」をオフにします")
        .setContentIntent(hideWatching(context))
        .build()

    private fun builder(context: Context, id: String, name: String, importance: Int): Notification.Builder {
        context.getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(id, name, importance).apply { setShowBadge(id == NEW) })
        return Notification.Builder(context, id).setSmallIcon(R.drawable.ic_notification).setColor(context.getColor(R.color.indigo))
    }

    private fun hideWatching(context: Context): PendingIntent {
        val i = Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
            .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            .putExtra(Settings.EXTRA_CHANNEL_ID, WATCH)
        return PendingIntent.getActivity(context, 0, i, PendingIntent.FLAG_IMMUTABLE)
    }

    private fun open(context: Context, columnId: String): PendingIntent {
        val i = Intent(context, MainActivity::class.java).putExtra(COLUMN, columnId)
        return PendingIntent.getActivity(context, columnId.hashCode(), i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
}
