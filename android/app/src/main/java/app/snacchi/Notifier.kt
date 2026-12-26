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

    /** まとめた通知。カラムの ID（`c1` など）とは重ならない */
    private const val HELD = "held"

    /** 通知を止めていた間の新着。1 つにまとめる */
    fun showHeld(context: Context, news: List<Triple<Column, String?, Int>>) {
        val lines = news.joinToString("\n") { (column, profile, count) -> val name = title(column, profile); val news = newsLine(column, count); tr("$name：$news", "$name: $news") }
        val n = builder(context, NEW, tr("新着", "New posts"), NotificationManager.IMPORTANCE_DEFAULT)
            .setContentTitle(tr("通知を止めていた間の新着", "New during quiet hours"))
            .setContentText(lines.lineSequence().joinToString(tr("、", ", ")))
            .setStyle(Notification.BigTextStyle().bigText(lines))
            .setContentIntent(open(context, null))
            .setAutoCancel(true)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(HELD, 1, n)
    }

    private fun newsLine(column: Column, count: Int) =
        if (column.site.countsOwnUnread) tr("通知 $count", plural(count, "unread notification")) else tr("新着 $count", "$count new")

    fun cancelHeld(context: Context) = cancel(context, HELD)

    private fun title(column: Column, profile: String?) = listOfNotNull(column.site.label, profile).joinToString(" ")

    /** 新着の通知。押すとそのカラムを開く。カラムごとに 1 つにまとめる */
    fun show(context: Context, column: Column, profile: String?, count: Int) {
        val n = builder(context, NEW, tr("新着", "New posts"), NotificationManager.IMPORTANCE_DEFAULT)
            .setContentTitle(title(column, profile))
            .setContentText(newsLine(column, count))
            .setContentIntent(open(context, column.id))
            .setAutoCancel(true)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(column.id, 1, n)
    }

    fun cancel(context: Context, columnId: String) =
        context.getSystemService(NotificationManager::class.java).cancel(columnId, 1)

    /** 常駐サービスの通知。OS の決まりで出す */
    fun watching(context: Context): Notification = builder(context, WATCH, tr("新着チェック中の表示", "Checking for new posts"), NotificationManager.IMPORTANCE_MIN)
        .setContentTitle(tr("新着チェック中", "Checking for new posts"))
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
