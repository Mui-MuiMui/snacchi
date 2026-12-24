package app.snacchi

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import app.snacchi.workspace.Column

object Notifier {
    const val COLUMN = "column"
    private const val NEW = "new"
    private const val WATCH = "watch"

    /** 新着の通知。押すとそのカラムを開く。カラムごとに 1 つにまとめる */
    fun show(context: Context, column: Column, profile: String?, count: Int) {
        val n = builder(context, NEW, "新着", NotificationManager.IMPORTANCE_DEFAULT)
            .setContentTitle(listOfNotNull(column.site.label, profile).joinToString(" "))
            .setContentText("${column.site.countLabel} $count")
            .setContentIntent(open(context, column.id))
            .setAutoCancel(true)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(column.id, 1, n)
    }

    fun cancel(context: Context, columnId: String) =
        context.getSystemService(NotificationManager::class.java).cancel(columnId, 1)

    /** 常駐サービスの通知。OS の決まりで出す */
    fun watching(context: Context): Notification = builder(context, WATCH, "新着チェック中の表示", NotificationManager.IMPORTANCE_MIN)
        .setContentTitle("新着チェック中")
        .setContentIntent(open(context, null))
        .setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE) // 何も言わないと、OS が 10 秒遅らせる
        .build()

    private fun builder(context: Context, id: String, name: String, importance: Int): Notification.Builder {
        context.getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(id, name, importance).apply { setShowBadge(id == NEW) })
        return Notification.Builder(context, id).setSmallIcon(R.drawable.ic_notification).setColor(context.getColor(R.color.indigo))
    }

    private fun open(context: Context, columnId: String?): PendingIntent {
        val i = Intent(context, MainActivity::class.java).putExtra(COLUMN, columnId)
        return PendingIntent.getActivity(context, columnId.hashCode(), i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
}
