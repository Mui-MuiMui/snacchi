package app.snacchi

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.MotionEvent
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.core.net.toUri
import app.snacchi.ui.MainScreen
import app.snacchi.ui.SnacchiTheme
import app.snacchi.ui.isDark
import com.google.zxing.client.android.Intents
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import java.time.LocalDate
import java.time.format.DateTimeFormatter

private const val ICON_FOR = "icon_for"

class MainActivity : ComponentActivity() {
    private var filesDone: ValueCallback<Array<Uri>>? = null

    private val pickFiles = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val many = r.data?.clipData?.let { clip -> Array(clip.itemCount) { clip.getItemAt(it).uri } }
        val picked = many ?: WebChromeClient.FileChooserParams.parseResult(r.resultCode, r.data)
        // file: は、選ぶ画面を出したアプリが snacchi 自身のファイル（ログイン情報）を指せてしまうので、受け取らない
        filesDone?.onReceiveValue(picked?.filter { it.scheme == "content" }?.toTypedArray()?.takeIf { it.isNotEmpty() })
        filesDone = null
    }
    private val folder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri -> if (uri != null) appState.setSaveFolder(uri) }
    private val exportTo = registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri -> if (uri != null) appState.exportSettings(uri) }
    private val importFrom = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) appState.readSettingsFile(uri) }
    /** アイコンの画像を選んでいるカラム。選ぶ画面の間に作り直されても覚えておく */
    private var iconFor: String? = null
    private val pickImage = registerForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        val column = iconFor
        iconFor = null
        if (uri != null && column != null) appState.setIconFromImage(column, uri)
    }
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (!ok && appState.watching) appState.message = tr("通知が許可されていません。端末の設定で、snacchi の通知を許可してください", "Notifications are blocked. Allow them for snacchi in your phone’s settings.")
    }

    private var afterLocalNetwork = {}
    private val askLocalNetwork = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        if (ok) afterLocalNetwork() else appState.message = tr("PC と通信できません。端末の設定で、snacchi に「付近のデバイス」を許可してください", "Can’t reach your PC. Allow “Nearby devices” for snacchi in your phone’s settings.")
    }
    private val scan = registerForActivityResult(ScanContract()) { r ->
        if (r.contents != null) appState.syncer.connect(r.contents)
        else if (r.originalIntent?.hasExtra(Intents.Scan.MISSING_CAMERA_PERMISSION) == true) appState.message = tr("カメラが許可されていません。端末の設定で、snacchi のカメラを許可してください", "Camera access is blocked. Allow it for snacchi in your phone’s settings.")
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        iconFor = savedInstanceState?.getString(ICON_FOR)
        val app = appState
        app.activityCreated(this)
        // 画面の作り直しや、履歴から開き直したときに、前の共有やリンクをもう一度開かない
        val again = savedInstanceState != null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (savedInstanceState == null) app.settingsOpen = false
        if (!again) handle(intent)
        setContent {
            val dark = isDark(app.workspace.settings.theme)
            SideEffect {
                val bars = if (dark) SystemBarStyle.dark(0) else SystemBarStyle.light(0, 0)
                enableEdgeToEdge(bars, bars)
            }
            // 通知をオンにしたときに、許可を聞く
            LaunchedEffect(app.watching) { if (app.watching && Build.VERSION.SDK_INT >= 33) askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS) }
            SnacchiTheme(dark) { MainScreen(app) }
        }
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) appState.firstTouch()
        return super.dispatchTouchEvent(event)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(ICON_FOR, iconFor)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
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

    private fun handle(intent: Intent) {
        // 動作確認で、カメラを使わずに QR コードの中身を渡す
        if (BuildConfig.DEBUG) intent.getStringExtra("sync_code")?.let { return appState.syncer.connect(it) }
        if (intent.action == Intent.ACTION_SEND) {
            appState.openText(intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty())
            return
        }
        if (intent.action == Intent.ACTION_VIEW) {
            intent.data?.let(appState::openPressed)
            return
        }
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

    /** 端末の「デフォルトで開く」。どのサイトのリンクを snacchi で開くかは、ここで利用者が選ぶ。この画面がない端末では、アプリの情報を開く */
    fun pickLinks() {
        val me = "package:$packageName".toUri()
        try {
            startActivity(Intent(Settings.ACTION_APP_OPEN_BY_DEFAULT_SETTINGS, me))
        } catch (_: ActivityNotFoundException) {
            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, me))
        }
    }

    private fun withLocalNetwork(then: () -> Unit) {
        if (appState.syncer.allowed || Build.VERSION.SDK_INT < 37) return then()
        afterLocalNetwork = then
        askLocalNetwork.launch(Manifest.permission.ACCESS_LOCAL_NETWORK)
    }

    /** PC の設定に出ている QR コードを読み取る */
    fun scanSyncCode() = withLocalNetwork {
        scan.launch(
            // 開いたときの向きのままにする。PC の画面に向けて傾けても回らない
            ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setBeepEnabled(false).setOrientationLocked(true)
                .setPrompt(tr("PC の snacchi に表示された QR コードを写してください", "Point the camera at the QR code in snacchi on your PC")),
        )
    }

    fun syncNow() = withLocalNetwork { appState.syncer.syncNow() }

    fun pickExport() = exportTo.launch("snacchi-settings-${LocalDate.now().format(DateTimeFormatter.BASIC_ISO_DATE)}.json")

    /** json の種類を正しく答えないアプリもあるので、種類では絞らない */
    fun pickImport() = importFrom.launch(arrayOf("*/*"))

    fun pickIcon(columnId: String) {
        iconFor = columnId
        pickImage.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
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
