package app.snacchi

import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock

/**
 * 通知がオンのカラムがある間の常駐。これがないと、裏に回って数秒で通信が止まり、やがて凍結される
 * （architecture.md §6）。画面を消すと CPU も眠るので、間隔を置いて短く起こす
 */
class WatchService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val n = Notifier.watching(this)
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, n)
        }
        running = true
        if (!appState.watching) stopSelf() else scheduleWake(this)
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
        getSystemService(AlarmManager::class.java).cancel(wakeIntent(this))
        super.onDestroy()
    }

    companion object {
        private var running = false

        /** 裏からは始められないので、画面が出ている間に呼ぶ。動いていれば始め直さない（払って消した常駐の通知が、また出るため） */
        fun sync(context: Context, on: Boolean) {
            val i = Intent(context, WatchService::class.java)
            if (on) {
                if (running) scheduleWake(context) else context.startForegroundService(i)
            } else {
                running = false // すぐにオンに戻されても始め直せるように、終わるのを待たない
                context.stopService(i)
            }
        }

        /** 言語が変わった。常駐の通知が出ていれば、その言語で出し直す。払って消したものは、また出さない */
        fun renamed(context: Context) {
            val shown = context.getSystemService(NotificationManager::class.java)
            if (shown.activeNotifications.any { it.id == 1 && it.tag == null }) shown.notify(1, Notifier.watching(context))
        }

        /** 次に起こす時刻を決める。眠っている間は、OS が間隔を 9 分ほどに延ばすことがある */
        fun scheduleWake(context: Context) {
            val every = context.appState.workspace.columns.filter { it.notifies }.minOfOrNull { it.autoRefreshSecs ?: 300 } ?: return
            // OS は、頼んだ時間の最大 75% まで遅らせる。いちばん遅れても間隔に収まるように、早めに頼む
            val wait = every * 1000L * 4 / 7
            context.getSystemService(AlarmManager::class.java)
                .setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + wait, wakeIntent(context))
        }

        private fun wakeIntent(context: Context): PendingIntent =
            PendingIntent.getBroadcast(context, 0, Intent(context, WakeReceiver::class.java), PendingIntent.FLAG_IMMUTABLE)
    }
}

/** 眠っている端末を短く起こす。その間にアプリの時計（1 秒ごと）が進み、更新と新着の確認が動く */
class WakeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "snacchi:watch")
            .acquire(AWAKE_MS)
        if (context.appState.watching) WatchService.scheduleWake(context)
    }

    private companion object {
        /** 読み込み直して、新着を数え終わるまでの時間 */
        const val AWAKE_MS = 40_000L
    }
}
