package app.snacchi.update

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.snacchi.WatchService
import app.snacchi.appState

/** インストールの結果を受け取る */
class UpdateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = context.appState.updater.answered(intent)
}

/** 新しい版に入れ替わった直後。入れ替えで終わった常駐を、また始める（この知らせのときは、裏からでも始められる） */
class ReplacedReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) WatchService.sync(context, context.appState.watching)
    }
}
