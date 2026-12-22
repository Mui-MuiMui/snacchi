package app.snacchi

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.core.net.toUri
import app.snacchi.ui.MainScreen
import app.snacchi.ui.SnacchiTheme
import app.snacchi.ui.isDark

class MainActivity : ComponentActivity() {
    private var filesDone: ValueCallback<Array<Uri>>? = null

    private val pickFiles = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val many = r.data?.clipData?.let { clip -> Array(clip.itemCount) { clip.getItemAt(it).uri } }
        filesDone?.onReceiveValue(many ?: WebChromeClient.FileChooserParams.parseResult(r.resultCode, r.data))
        filesDone = null
    }
    private val folder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri -> if (uri != null) appState.setSaveFolder(uri) }
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (!ok && appState.notifying) appState.message = "通知が許可されていません。端末の設定で、snacchi の通知を許可してください"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = appState
        app.activityCreated(this)
        openColumn(intent)
        setContent {
            val dark = isDark(app.workspace.settings.theme)
            SideEffect {
                val bars = if (dark) SystemBarStyle.dark(0) else SystemBarStyle.light(0, 0)
                enableEdgeToEdge(bars, bars)
            }
            // 裏でも新着を確かめるカラムができたときと、通知をオンにしたときに、許可を聞く
            LaunchedEffect(app.watching, app.notifying) { if (app.watching && Build.VERSION.SDK_INT >= 33) askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS) }
            SnacchiTheme(dark) { MainScreen(app) }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openColumn(intent)
    }

    override fun onStart() {
        super.onStart()
        appState.activityStarted()
        WatchService.sync(this, appState.watching)
    }

    override fun onStop() {
        appState.activityStopped()
        super.onStop()
    }

    override fun onDestroy() {
        appState.activityDestroyed(this)
        super.onDestroy()
    }

    private fun openColumn(intent: Intent) {
        val id = intent.getStringExtra(Notifier.COLUMN) ?: return
        appState.show(id)
        Notifier.cancel(this, id)
    }

    /** いまの保存先か Pictures から始める。最上位は OS が選ばせてくれない */
    fun pickFolder() {
        val now = appState.workspace.settings.saveRoot
        val id = if (now.isEmpty()) "primary:Pictures" else DocumentsContract.getTreeDocumentId(now.toUri())
        folder.launch(DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", id))
    }

    fun chooseFiles(params: WebChromeClient.FileChooserParams, done: ValueCallback<Array<Uri>>): Boolean {
        filesDone?.onReceiveValue(null)
        filesDone = done
        val i = params.createIntent()
        if (params.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE) i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        pickFiles.launch(i)
        return true
    }
}
