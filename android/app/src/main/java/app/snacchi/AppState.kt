package app.snacchi

import android.animation.ValueAnimator
import android.app.Application
import android.app.UiModeManager
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.animation.doOnEnd
import androidx.core.net.toUri
import androidx.webkit.Profile
import androidx.webkit.ProfileStore
import app.snacchi.media.PostAction
import app.snacchi.media.Saver
import app.snacchi.media.actionsFor
import app.snacchi.media.iconFromImage
import app.snacchi.media.iconFromSite
import app.snacchi.site.Announcements
import app.snacchi.site.ColumnHost
import app.snacchi.site.FailReason
import app.snacchi.site.HostEvents
import app.snacchi.site.NOTICE_MS
import app.snacchi.site.Notice
import app.snacchi.site.PostLink
import app.snacchi.site.PostRef
import app.snacchi.site.Resolved
import app.snacchi.sync.Synced
import app.snacchi.sync.Syncer
import app.snacchi.update.Updater
import app.snacchi.workspace.Column
import app.snacchi.workspace.ColumnSet
import app.snacchi.workspace.Command
import app.snacchi.workspace.Language
import app.snacchi.workspace.LaterPost
import app.snacchi.workspace.ReadLater
import app.snacchi.workspace.ReadLaterFile
import app.snacchi.workspace.Reusable
import app.snacchi.workspace.SaveFailures
import app.snacchi.workspace.SettingsFile
import app.snacchi.workspace.ProfileName
import app.snacchi.workspace.SharedProfile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Store
import app.snacchi.workspace.Theme
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceException
import app.snacchi.workspace.apply
import app.snacchi.workspace.SyncChoices
import app.snacchi.workspace.SyncRow
import app.snacchi.workspace.sharedProfiles
import app.snacchi.workspace.syncRows
import app.snacchi.workspace.syncs
import app.snacchi.workspace.takeShared
import app.snacchi.workspace.atStartPages
import app.snacchi.workspace.keptNotice
import app.snacchi.workspace.withDefaultSetNamed
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.time.LocalTime
import java.util.concurrent.Executors

/** 設定ファイルは、カラムのアイコンを入れても 1 MB ほど。違うファイルを選んでも、丸ごと読み込まないようにする */
private const val MAX_SETTINGS_FILE_BYTES = 8 * 1024 * 1024

private fun InputStream.readAtMost(max: Int): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(8192)
    while (out.size() < max) {
        val n = read(buffer)
        if (n < 0) break
        out.write(buffer, 0, n)
    }
    return out.toByteArray()
}

class SnacchiApp : Application() {
    lateinit var state: AppState
        private set

    override fun onCreate() {
        super.onCreate()
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        Langs.readOs()
        Langs.follow(Language.System)
        state = AppState(this)
    }

    /** OS の言語が変わったとき。アプリは生きたまま、画面だけが作り直される */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        Langs.readOs()
        state.applyLanguage()
    }
}

val Context.appState: AppState get() = (applicationContext as SnacchiApp).state

/** 長押しで開いたシート */
data class PostSheet(val columnId: String, val post: PostRef, val actions: List<PostAction>, val text: String?, val thumb: String?, val name: String? = null)

/** コピーや共有、リンクで渡された URL を開く前に、利用者に決めてもらうこと */
sealed interface PendingOpen {
    val link: PostLink

    /** そのサイトのカラムが複数ある。勝手に選ぶと、見せたくないアカウントのおすすめに影響する */
    data class Choose(override val link: PostLink) : PendingOpen

    /** そのサイトのカラムがない */
    data class NoColumn(override val link: PostLink) : PendingOpen
}

/** 書きかけの文があるカラムで `url` を開いてよいかを、利用者に確かめる。`search` は、まとめて検索で開くページか */
data class DraftOpen(val columnId: String, val url: String, val search: Boolean)

/** `opens` は開くカラムの数。この版の知らないサイトのものは開けないので数えない */
data class PendingImport(val file: SettingsFile, val opens: Int)

/** ワークスペースとカラムの持ち主。画面と常駐サービスの両方が使うので、Activity より長く生きる。メインスレッドで使う */
class AppState(private val app: Application) : HostEvents, Synced {
    private val store = Store(File(app.filesDir, "workspace.json"))
    private val laterFile = ReadLaterFile(File(app.filesDir, "read-later.json"))
    private val writer = Executors.newSingleThreadExecutor()
    private val saveFailures = SaveFailures()
    /** 利用者が選んだファイルの読み書き。クラウドのファイルは待たされることがあるので、設定の保存とは分ける */
    private val files = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private val saver = Saver(app)
    /** アイコンの取得と画像の処理。遅いサイトを待つ間も、ほかのカラムのアイコンを変えられるように、並べて動かす */
    private val iconWork = Executors.newCachedThreadPool()
    /** カラムごとの、アイコンを変える最後の操作の番号。時間のかかった前の操作が、あとから上書きしないように */
    private val iconRequests = mutableMapOf<String, Int>()
    private var iconRequest = 0
    private val hosts = mutableMapOf<String, ColumnHost>()
    val updater = Updater(app, ::anyDraft, saver::whenDone)

    /** カラムに結び付かない知らせ。`load` が使うので先に置く */
    var message by mutableStateOf<String?>(null)
    private var doneMessage: String? = null
    private val clearDone = Runnable { if (message == doneMessage) message = null }
    var workspace by mutableStateOf(load())
        private set
    var currentId by mutableStateOf(workspace.shown.firstOrNull()?.id)
        private set

    override var readLater by mutableStateOf(laterFile.load { message = tr("「あとで見る」を読み込めませんでした", "Couldn’t read your saved posts") })
        private set
    val syncer = Syncer(app, this)

    private val announced = Announcements()

    /** 通知を止めている間に新着があったカラム。時間帯が終わったら、まとめて知らせる */
    private val held = linkedSetOf<String>()

    /** まとめた通知に出ているカラム */
    private val inHeldNotice = mutableSetOf<String>()

    /** セットごとの、最後に見ていたカラム */
    private val lastShown = mutableMapOf<String, String>()

    /** 横並びで出しているか。横並びの間は、すべてのカラムが見えているとみなす */
    var wide by mutableStateOf(false)
        private set
    var sheet by mutableStateOf<PostSheet?>(null)

    /** 一部を選んでコピーするために開いている、投稿の本文 */
    var selecting by mutableStateOf<String?>(null)
    var fullscreen by mutableStateOf<Pair<View, WebChromeClient.CustomViewCallback>?>(null)
        private set
    var pendingOpen by mutableStateOf<PendingOpen?>(null)

    /** 1 つずつ確かめる */
    var drafts by mutableStateOf(emptyList<DraftOpen>())
        private set

    /** 読み込む設定ファイル。今のカラムと入れ替えてよいかを確かめている */
    var pendingImport by mutableStateOf<PendingImport?>(null)

    /** 設定の画面を出しているか */
    var settingsOpen by mutableStateOf(false)

    /** 「あとで見る」の一覧を出しているか */
    var readLaterOpen by mutableStateOf(false)
        private set

    /** 一覧を開く。PC で変えた分も見えるように、同期する */
    fun openReadLater() {
        readLaterOpen = true
        syncer.opened()
    }

    fun closeReadLater() {
        readLaterOpen = false
    }

    /** まとめて検索の画面を出しているか */
    var searchOpen by mutableStateOf(false)

    /** まとめて検索で、利用者が選んだり外したりしたカラム。アプリを閉じるまで覚えておく。記録にないカラムは `searchDefaults` に従う */
    var searchChoice by mutableStateOf(emptyMap<String, Boolean>())

    /** まとめて検索で使えるカラム */
    val searchable: List<Column> get() = workspace.shown.filter { it.site.searchPrefix != null }

    var barHidden by mutableStateOf(false)
        private set

    /** 横並びのとき、選んだカラムまで動かす合図。触っただけのときは動かさない */
    var reveal by mutableIntStateOf(0)
        private set

    /** 横スワイプで動かしている幅（px）。0 なら動かしていない */
    var drag by mutableFloatStateOf(0f)
        private set
    private var settling: ValueAnimator? = null

    /** 横並びで、隣のカラムへ動かす合図（向き） */
    var nudge by mutableStateOf(0 to 0)
        private set
    var overflowing = false

    /** いまの画面。ファイル選択を出すのに使う */
    private var screen: MainActivity? = null
    /** 表に出ている Activity の数。画面を作り直すとき、古いほうの終わりが新しいほうの始まりより後に来ることがある */
    private var started = 0
    private val foreground: Boolean get() = started > 0
    private var ticks = 0

    init {
        applyTheme()
        main.post { forgetDeletedProfiles() }
        // 最初の 1 回は待つ。起動したばかりの画面より先に、裏のものとしてページを作らないため
        main.postDelayed(object : Runnable {
            override fun run() {
                tick()
                main.postDelayed(this, 1000)
            }
        }, 1000)
    }

    private fun load(): Workspace = try {
        store.load().also {
        Langs.follow(it.settings.language)
        message = it.keptNotice
    }.atStartPages()
    } catch (_: Exception) {
        message = tr("設定を読み込めなかったので、初期状態で起動します", "Couldn’t read your settings, so snacchi started fresh")
        store.setAside()
    }

    fun host(column: Column): ColumnHost = hosts.getOrPut(column.id) { ColumnHost(app, column, this) }

    override val sharedProfiles: List<SharedProfile> get() = workspace.sharedProfiles

    override val syncChoices: SyncChoices get() = workspace.sync

    override fun takeShared(choices: SyncChoices, theirs: List<SharedProfile>): Boolean {
        val before = workspace
        val next = before.takeShared(choices, theirs, System.currentTimeMillis() / 1000)
        if (next == before) return false
        commit(next)
        (before.profiles.map { it.id } - next.profiles.map { it.id }.toSet()).forEach(::clearProfile)
        forgetUnsentDeletions()
        return true
    }

    /** 「あとで見る」の削除を PC に伝えるか */
    private val tellsLater: Boolean get() = syncer.connected && workspace.sync.later.on

    /** 「あとで見る」の同期をオフにしたら、PC に伝えるための削除の記録を捨てる */
    private fun forgetUnsentDeletions() {
        if (!workspace.sync.later.on) readLater.forgetDeleted().let { if (it != readLater) keepLater(it) }
    }

    /** 同期するかを選べるプロファイル */
    val syncRows: List<SyncRow> get() = workspace.syncRows(syncer.pairing?.profiles.orEmpty())

    /** 削除すると、PC からも削除されるか */
    fun deletesOnPc(profile: app.snacchi.workspace.Profile): Boolean = syncer.connected && workspace.syncs(profile)

    fun dispatch(cmd: Command): Boolean {
        // 同期していない間の削除は、あとでつないだ PC に伝えない
        val gone = (cmd as? Command.DeleteProfile)?.takeIf { !syncer.connected }?.let { c -> workspace.profiles.find { it.id == c.id } }
        val next = try {
            (if (gone != null) workspace.apply(Command.SetProfileSync(listOf(ProfileName(gone.site, gone.name)), false)) else workspace).apply(cmd)
        } catch (e: WorkspaceException) {
            message = e.message
            return false
        }
        commit(next)
        if (cmd is Command.DeleteProfile) clearProfile(cmd.id)
        if (cmd is Command.SetSyncFeature) forgetUnsentDeletions()
        when (cmd) {
            is Command.SetColumnIcon, is Command.AddWebColumn, is Command.CreateProfile, is Command.RenameProfile, is Command.DeleteProfile, is Command.SetSyncFeature, is Command.SetProfileSync, is Command.Import -> syncer.changed()
            else -> Unit
        }
        if (cmd is Command.UpdateSettings || cmd is Command.Import) {
            applyTheme()
            applyLanguage()
            // 設定を変えて止めるのをやめたときは、画面を見ているので知らせない
            if (!quiet) held.clear()
        }
        if (cmd is Command.Import) next.keptNotice?.let { message = it }
        return true
    }

    /** サイトとプロファイルを選んでカラムを足す。`newName` があれば、プロファイルも作る。`address` は `SiteId.Web` のときの URL。`set` は足す先で、なければ今のセット */
    fun addColumn(site: SiteId, profileId: String?, newName: String?, address: String? = null, set: String? = null): Boolean {
        if (newName != null && !dispatch(Command.CreateProfile(site, newName))) return false
        val id = profileId ?: workspace.profiles.last().id
        if (!dispatch(if (address != null) Command.AddWebColumn(address, id, set) else Command.AddColumn(site, id, set))) return false
        workspace.columns.last().let { if (it.set == workspace.currentSet) show(it.id) }
        return true
    }

    /** ほかのセットのカラムのコピーと、カラムを閉じたプロファイルのカラムを、セットに足す */
    fun addReused(picked: List<Reusable>, set: String) {
        val had = workspace.columns.size
        for (r in picked) if (!dispatch(if (r.column != null) Command.CopyColumnToSet(r.column.id, set) else Command.AddColumn(r.profile.site, r.profile.id, set))) return
        workspace.columns.getOrNull(had)?.let { if (it.set == workspace.currentSet) show(it.id) }
    }

    /** 別のセットのカラムなら、そのセットに切り替える */
    fun show(id: String) {
        val column = workspace.columns.find { it.id == id } ?: return
        if (column.set != workspace.currentSet) switchSet(column.set)
        currentId = id
        barHidden = false
        reveal++
        updateVisibility()
    }

    fun switchSet(id: String) {
        barHidden = false
        if (dispatch(Command.SwitchSet(id))) reveal++
    }

    /** そのサイトのカラム。今のセットになければ、ほかのセットから探す */
    fun columnsOf(site: SiteId): List<Column> =
        workspace.shown.filter { it.site == site }.ifEmpty { workspace.columns.filter { it.site == site } }

    /** コピーしてある URL を開く。クリップボードは、これが呼ばれたときだけ読む */
    fun openCopied() {
        val clip = app.getSystemService(ClipboardManager::class.java).primaryClip
        openText(clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(app)?.toString().orEmpty())
    }

    /** 文の中の URL を、そのサイトのカラムで開く。複数あれば選んでもらう */
    fun openText(text: String) {
        val link = PostLink.find(text)
        if (link == null) {
            message = tr("対応サイトの URL が見つかりません", "No URL from a supported site was found")
            return
        }
        open(link)
    }

    /** ほかのアプリで押されたリンクを開く。ログインの画面と、カラムのないサイトは、ブラウザに渡す */
    fun openPressed(url: Uri) {
        PostLink.pressed(url.toString())?.takeIf { columnsOf(it.site).isNotEmpty() }?.let { return open(it) }
        if (url.scheme != "https" && url.scheme != "http") return
        // `https:` だけを開けるアプリ、つまり既定のブラウザを名指しする。ふつうに渡すと、また snacchi に届く
        val browser = Intent(Intent.ACTION_VIEW, "https:".toUri()).addCategory(Intent.CATEGORY_BROWSABLE)
        try {
            app.startActivity(Intent(Intent.ACTION_VIEW, url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).apply { selector = browser })
        } catch (_: ActivityNotFoundException) {
            message = tr("開けるアプリがありません", "No app can open this")
        }
    }

    private fun open(link: PostLink) {
        val mine = columnsOf(link.site)
        when (mine.size) {
            0 -> pendingOpen = PendingOpen.NoColumn(link)
            1 -> openChecked(mine[0], link)
            else -> pendingOpen = PendingOpen.Choose(link)
        }
    }

    fun openLater(post: LaterPost) {
        PostLink.normalize(post.url)?.let(::open) ?: run { message = tr("開けない URL です", "This URL can’t be opened") }
    }

    fun removeLater(post: LaterPost) {
        keepLater(readLater.without(post.url, System.currentTimeMillis() / 1000, record = tellsLater))
        writer.execute { laterFile.removeThumb(post.url) }
        syncer.changed()
    }

    /** 利用者がタグを変えた。`record` は、削除を PC に伝えるか。変わらなければ何もしない */
    fun editLater(change: (list: ReadLater, now: Long, record: Boolean) -> ReadLater) {
        val next = change(readLater, System.currentTimeMillis() / 1000, tellsLater)
        if (next == readLater) return
        keepLater(next)
        syncer.changed()
    }

    /** タグの絞り込みを「どれかを含む」にするか */
    var laterAnyTag by mutableStateOf(laterFile.anyTag)
        private set

    fun chooseAnyTag(any: Boolean) {
        laterAnyTag = any
        writer.execute {
            try {
                laterFile.anyTag = any
            } catch (e: IOException) {
                Log.w("snacchi", "read-later-any-tag", e)
            }
        }
    }

    override fun replaceLater(next: ReadLater, saved: (Boolean) -> Unit) {
        val gone = readLater.posts.map { it.url } - next.posts.map { it.url }.toSet()
        keepLater(next, saved)
        writer.execute { gone.forEach(laterFile::removeThumb) }
    }

    override fun keepSyncedThumb(url: String, jpeg: ByteArray) = keepThumb(url, jpeg) {}

    override fun tell(message: String) {
        this.message = message
    }

    /** できたことの知らせ。カラムの知らせと同じで、自動で消える */
    override fun tellDone(message: String) {
        this.message = message
        doneMessage = message
        main.removeCallbacks(clearDone)
        main.postDelayed(clearDone, NOTICE_MS)
    }

    override fun laterThumb(name: String): File = laterFile.thumb(name)

    /** 画像を置いてから、一覧に出す。その間に一覧から削除されていれば、画像も消す */
    private fun keepThumb(url: String, jpeg: ByteArray, done: () -> Unit) = writer.execute {
        val name = try {
            laterFile.saveThumb(url, jpeg)
        } catch (e: IOException) {
            Log.w("snacchi", "read-later-thumbs", e)
            return@execute
        }
        main.post {
            if (readLater.posts.any { it.url == url }) {
                keepLater(readLater.withThumb(url, name))
                done()
            } else {
                writer.execute { laterFile.removeThumb(url) }
            }
        }
    }

    private fun keepLater(next: ReadLater, saved: (Boolean) -> Unit = {}) {
        readLater = next
        writer.execute {
            try {
                laterFile.save(next)
                saved(true)
            } catch (e: IOException) {
                Log.w("snacchi", "read-later.json", e)
                main.post { message = tr("「あとで見る」を保存できませんでした", "Couldn’t save your list") }
                saved(false)
            }
        }
    }

    /** 書きかけの文があれば、開く前に確かめる */
    fun openChecked(column: Column, link: PostLink) {
        pendingOpen = null
        host(column).checkDraft { draft ->
            if (draft) ask(DraftOpen(column.id, link.url, search = false)) else openIn(column.id, link)
        }
    }

    private fun ask(open: DraftOpen) {
        drafts = drafts.filter { it.columnId != open.columnId } + open
    }

    fun answerDraft(open: DraftOpen, discard: Boolean) {
        drafts = drafts - open
        val column = workspace.columns.find { it.id == open.columnId }
        if (!discard || column == null) return
        reveal(column.id)
        if (open.search) host(column).search(open.url) else host(column).navigate(open.url)
    }

    /** 選んだカラムで、それぞれのサイトの検索のページを 1 回ずつ開く */
    fun search(query: String, columns: List<Column>) {
        searchOpen = false
        for (c in columns) {
            val url = c.site.searchUrl(query) ?: continue
            host(c).checkDraft { draft -> if (draft) ask(DraftOpen(c.id, url, search = true)) else host(c).search(url) }
        }
        // 先に見せると、まだ開いていないカラムが、前のページも読み込んでしまう
        reveal((columns.find { it.id == currentId } ?: columns.first()).id)
    }

    /** どれかのカラムに書きかけの文があるか。答えないページは待ち続けない */
    private fun anyDraft(done: (Boolean) -> Unit) {
        val open = hosts.values.filter { it.web != null }
        var left = open.size
        var answered = false
        fun answer(draft: Boolean) {
            if (answered) return
            answered = true
            done(draft)
        }
        if (open.isEmpty()) return answer(false)
        open.forEach { it.checkDraft { draft -> if (draft || --left == 0) answer(draft) } }
        main.postDelayed({ answer(false) }, 5000)
    }

    fun openIn(columnId: String, link: PostLink) {
        pendingOpen = null
        reveal(columnId)
        workspace.columns.find { it.id == columnId }?.let { host(it).navigate(link.url) }
    }

    private fun reveal(columnId: String) {
        settingsOpen = false // 開いたままだと、リンクの行き先が見えない
        readLaterOpen = false
        show(columnId)
    }

    fun step(by: Int) {
        val i = workspace.shown.indexOfFirst { it.id == currentId }
        workspace.shown.getOrNull(i + by)?.let { show(it.id) }
    }

    fun setLayout(wide: Boolean) {
        if (this.wide == wide) return
        this.wide = wide
        updateVisibility()
    }

    fun run(action: PostAction) {
        val s = sheet ?: return
        sheet = null
        val host = hosts[s.columnId] ?: return
        when (action) {
            is PostAction.CopyUrl -> copy(host, action.url, tr("URL をコピーしました", "URL copied"))
            is PostAction.ReadLater -> LaterPost.of(s.post, s.text, System.currentTimeMillis() / 1000, s.name)?.let {
                keepLater(readLater.with(it))
                if (s.thumb != null) saver.thumb(host, s.post, s.thumb) { jpeg -> keepThumb(it.url, jpeg, syncer::changed) }
                syncer.changed()
                notice(host, Notice(tr("「あとで見る」に追加しました", "Saved for later")))
            }
            is PostAction.CopyText -> copy(host, action.text, tr("本文をコピーしました", "Text copied"))
            is PostAction.SelectText -> selecting = action.text
            is PostAction.Unavailable -> Unit
            is PostAction.Save -> saver.save(host, s.post, action.media, workspace.settings)
        }
    }

    private fun copy(host: ColumnHost, text: String, done: String) {
        app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("snacchi", text))
        notice(host, Notice(done))
    }

    fun activityStarted() {
        started++
        updateVisibility()
        if (started == 1) syncer.appOpened()
        updater.check()
    }

    fun activityStopped() {
        started--
        if (!foreground) {
            syncer.appClosed()
            hosts.values.forEach { it.setVisible(false); it.appHidden() }
            flush()
        }
    }

    fun activityCreated(activity: MainActivity) {
        screen = activity
        hosts.values.forEach { it.screenReplaced() }
    }

    override fun screen(): Context? = screen

    override fun inUse(column: Column): Boolean = currentId == column.id

    override fun inCurrentSet(column: Column): Boolean = column.set == workspace.currentSet

    fun moveToSet(column: Column, set: ColumnSet) {
        if (dispatch(Command.MoveColumnToSet(column.id, set.id))) tellDone(tr("「${set.name}」に移動しました", "Moved to “${set.name}”"))
    }

    fun copyToSet(column: Column, set: ColumnSet) {
        if (dispatch(Command.CopyColumnToSet(column.id, set.id))) tellDone(tr("「${set.name}」にコピーしました", "Copied to “${set.name}”"))
    }

    /** 作り直しのときは、新しい画面がもう使っているので触らない */
    fun activityDestroyed(activity: MainActivity) {
        if (screen !== activity) return
        screen = null
        hosts.values.forEach { it.attach(null) }
    }

    fun pickSaveFolder() = screen?.pickFolder()

    /** 保存先を決める。null なら最初の場所（`Pictures/snacchi`）に戻す */
    fun setSaveFolder(folder: Uri?) {
        val resolver = app.contentResolver
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        // 端末を再起動しても使えるように、許可を持ち続ける。前のフォルダの分は返す
        if (folder != null) resolver.takePersistableUriPermission(folder, flags)
        resolver.persistedUriPermissions.filter { it.uri != folder }.forEach { resolver.releasePersistableUriPermission(it.uri, flags) }
        dispatch(Command.UpdateSettings(workspace.settings.copy(saveRoot = folder?.toString() ?: "")))
    }

    fun pickLinks() = screen?.pickLinks()

    fun scanSyncCode() = screen?.scanSyncCode()

    fun syncNow() = screen?.syncNow()

    fun pickExport() = screen?.pickExport()

    fun pickImport() = screen?.pickImport()

    fun exportSettings(to: Uri) {
        val json = SettingsFile.of(workspace).toJson()
        files.execute {
            val saved = runCatching { (app.contentResolver.openOutputStream(to, "wt") ?: throw IOException()).use { it.write(json.toByteArray()) } }
            main.post { if (saved.isSuccess) tellDone(tr("書き出しました", "Exported")) else message = tr("書き出せませんでした", "Couldn’t export") }
        }
    }

    /** 選んだファイルを読む。今のカラムがあれば、入れ替える前に確かめる */
    fun readSettingsFile(from: Uri) {
        files.execute {
            val file = runCatching {
                val bytes = (app.contentResolver.openInputStream(from) ?: throw IOException()).use { it.readAtMost(MAX_SETTINGS_FILE_BYTES) }
                SettingsFile.parse(bytes.decodeToString())
            }
            main.post {
                file.mapCatching { PendingImport(it, workspace.apply(Command.Import(it)).columns.size) }
                    .onSuccess { if (workspace.columns.isEmpty() && workspace.kept.columns.isEmpty()) dispatch(Command.Import(it.file)) else pendingImport = it }
                    .onFailure { val why = (it as? WorkspaceException)?.message ?: tr("ファイルを開けません", "the file can’t be opened"); message = tr("読み込めませんでした：$why", "Couldn’t import: $why") }
            }
        }
    }

    fun pickIcon(column: Column) = screen?.pickIcon(column.id)

    fun setIconFromImage(columnId: String, image: Uri) =
        makeColumnIcon(columnId, startIconRequest(columnId), { tr("この画像は、アイコンにできません", "This image can’t be used as an icon") }) { iconFromImage(app.contentResolver, image) }

    /** いまのページのアイコンにする。押されたときだけ取りに行く */
    fun setIconFromSite(column: Column) {
        val host = host(column)
        val userAgent = host.userAgent ?: return
        val request = startIconRequest(column.id)
        host.findIcons { urls ->
            makeColumnIcon(column.id, request, { tr("ファビコンを取得できませんでした", "Couldn’t get the site’s favicon") }) { iconFromSite(urls, userAgent) }
        }
    }

    fun resetIcon(column: Column) {
        startIconRequest(column.id)
        dispatch(Command.SetColumnIcon(column.id, null))
    }

    private fun startIconRequest(columnId: String): Int = (++iconRequest).also { iconRequests[columnId] = it }

    private fun makeColumnIcon(columnId: String, request: Int, failure: () -> String, make: () -> String?) = iconWork.execute {
        val icon = try {
            make()
        } catch (e: Exception) {
            Log.w("snacchi", "column icon", e)
            null
        } catch (e: OutOfMemoryError) {
            Log.w("snacchi", "column icon", e)
            null
        }
        main.post {
            // 待っている間に閉じたカラムには、何もしない
            if (iconRequests[columnId] != request || workspace.columns.none { it.id == columnId }) return@post
            if (icon == null) message = failure() else dispatch(Command.SetColumnIcon(columnId, icon))
        }
    }

    fun closeFullscreen() {
        fullscreen?.second?.onCustomViewHidden()
        fullscreen = null
    }

    /** 新着を通知するカラムがあるか。あれば常駐サービスを動かす */
    val watching: Boolean get() = workspace.columns.any { it.notifies }

    /** 1 秒ごと。端末が眠っている間は止まるので、常駐サービスが起こして呼ぶ */
    fun tick() {
        val s = workspace.settings
        if (ticks++ % 5 == 0) {
            val now = SystemClock.elapsedRealtime()
            for (c in workspace.columns) {
                if (c.pinned || hosts[c.id]?.web != null) host(c).tick(now, foreground, s.suspendAfterSecs, s.discardAfterSecs)
            }
            tellHeld()
            clearHeldNotice()
            if (saveFailures.failing) flush()
        } else {
            hosts.values.forEach { if (it.state.newItems > 0 && !it.state.loading) it.checkNewItems() }
        }
        hosts.values.forEach { it.takeLiked() }
    }

    // ---- ColumnHost から

    override fun urlChanged(column: Column, url: String) {
        if (workspace.columns.none { it.id == column.id && it.url != url }) return
        workspace = workspace.copy(columns = workspace.columns.map { if (it.id == column.id) it.copy(url = url) else it })
        hosts[column.id]?.update(workspace.columns.first { it.id == column.id })
        main.removeCallbacks(save)
        main.postDelayed(save, 3000) // 移動のたびには書かない
    }

    override fun resolved(column: Column, result: Result<Resolved>) {
        val host = hosts[column.id] ?: return
        when (val r = result.getOrNull()) {
            is Resolved.Found -> sheet = PostSheet(column.id, r.post, actionsFor(r.post, r.hit, r.text), r.text, r.thumb, r.name)
            is Resolved.NotFound -> if (r.reason == FailReason.DataMissing || r.reason == FailReason.AdapterMissing) unreadable(host)
            null -> unreadable(host)
        }
    }

    override fun liked(column: Column, post: PostRef) {
        saver.save(hosts[column.id] ?: return, post, post.media, workspace.settings, liked = true)
    }

    private fun unreadable(host: ColumnHost) =
        notice(host, Notice(tr("この投稿から情報を取得できませんでした。サイトの仕様が変わった可能性があります", "Couldn’t read this post. The site may have changed."), failed = true))

    override fun newItems(column: Column, count: Int) {
        // サイト自身の未読の数は、一覧の中身ではなく通知の数なので、一覧を見ていても知らせる
        val looking = !column.site.countsOwnUnread && foreground && workspace.shown.any { it.hasSameNews(column) && (wide || currentId == it.id) }
        if (looking || !announced.admit(column, count, SystemClock.elapsedRealtime())) return
        held -= column.id
        if (quiet) held += column.id else Notifier.show(app, column, workspace.profileOf(column)?.name, count)
    }

    private val quiet: Boolean get() = LocalTime.now().let { workspace.settings.quietHours.contains(it.hour * 60 + it.minute) }

    /** 通知を止める時間帯が終わっていれば、その間の新着のうち、まだ見ていないものを 1 つの通知で知らせる */
    private fun tellHeld() {
        if (held.isEmpty() || quiet) return
        val unseen = held.mapNotNull { id ->
            val column = workspace.columns.find { it.id == id && it.notifies }
            val count = hosts[id]?.state?.newItems ?: 0
            if (column == null || count == 0) null else Triple(column, workspace.profileOf(column)?.name, count)
        }
            // 同じ新着を数えるカラムは、はじめの 1 つだけにする
            .fold(emptyList<Triple<Column, String?, Int>>()) { once, news -> if (once.any { it.first.hasSameNews(news.first) }) once else once + news }
        held.clear()
        if (unseen.size > 1) {
            unseen.forEach { Notifier.cancel(app, it.first.id) } // 止める前に出した分は、まとめた通知に入っている
            inHeldNotice.clear()
            inHeldNotice += unseen.map { it.first.id }
            Notifier.showHeld(app, unseen)
        } else {
            unseen.forEach { (column, profile, count) -> Notifier.show(app, column, profile, count) }
        }
    }

    /** まとめた通知に出ている新着をすべて見たら、通知を消す */
    private fun clearHeldNotice() {
        if (inHeldNotice.isEmpty() || inHeldNotice.any { (hosts[it]?.state?.newItems ?: 0) > 0 }) return
        inHeldNotice.clear()
        Notifier.cancelHeld(app)
    }

    override fun allRead(column: Column) = Notifier.cancel(app, column.id)

    override fun chooseFiles(params: WebChromeClient.FileChooserParams, done: ValueCallback<Array<Uri>>) =
        screen?.chooseFiles(params, done) ?: false

    override fun fullscreen(view: View?, close: WebChromeClient.CustomViewCallback?) {
        fullscreen = if (view != null && close != null) view to close else null
    }

    override fun scrolled(column: Column, dy: Int) {
        if (wide || column.id != currentId) return
        val slop = 12 * app.resources.displayMetrics.density
        if (dy == Int.MIN_VALUE || dy < -slop) barHidden = false else if (dy > slop) barHidden = true
    }

    /** 横並びで触ったカラムを覚える。折りたたみ端末を閉じたとき、続きをそのカラムで見せる */
    override fun touched(column: Column) {
        currentId = column.id
    }

    /** 画面に最初の指が触れるところ */
    fun firstTouch() = hosts.values.forEach { it.noFingers() }

    override fun canSwipe() = settling == null && workspace.shown.size > 1 && (!wide || overflowing)

    override fun swiping(dx: Float) {
        if (wide) return
        if (drag == 0f) neighbors().forEach { host(it).setVisible(true) }
        // 隣がない向きは、少しだけ動かして「ここが端」と分かるようにする
        drag = if (neighbor(if (dx < 0) 1 else -1) == null) dx * 0.25f else dx
    }

    override fun swiped(to: Int) {
        if (wide) {
            if (to != 0) nudge = nudge.first + 1 to to
            return
        }
        val next = neighbor(to).takeIf { to != 0 }
        val width = app.resources.displayMetrics.widthPixels.toFloat()
        settling = ValueAnimator.ofFloat(drag, if (next == null) 0f else -to * width).apply {
            duration = 180
            addUpdateListener { drag = it.animatedValue as Float }
            doOnEnd {
                settling = null
                drag = 0f
                // 動いている間に別のセットへ切り替えられていたら、戻さない
                if (next != null && inCurrentSet(next)) show(next.id) else updateVisibility()
            }
            start()
        }
    }

    private fun neighbor(by: Int): Column? = workspace.shown.let { it.getOrNull(it.indexOfFirst { c -> c.id == currentId } + by) }
    private fun neighbors() = listOfNotNull(neighbor(-1), neighbor(1))

    // ---- 内部

    private val save = Runnable { flush() }

    private fun flush() {
        main.removeCallbacks(save)
        val ws = workspace
        writer.execute {
            val saved = try {
                store.save(ws)
                true
            } catch (e: Exception) {
                Log.w("snacchi", "save failed", e)
                false
            }
            main.post { if (saveFailures.report(saved)) message = tr("設定を保存できませんでした", "Couldn’t save your settings") }
        }
    }

    private fun commit(next: Workspace) {
        currentId?.let { lastShown[workspace.currentSet] = it }
        workspace = next
        val ids = next.columns.map { it.id }.toSet()
        (hosts.keys - ids).forEach { hosts.remove(it)?.destroy() }
        // 閉じたカラムの番号は、あとで足すカラムが使うことがある
        iconRequests.keys.retainAll(ids)
        next.columns.forEach { hosts[it.id]?.update(it) }
        val shown = next.shown.map { it.id }
        if (currentId !in shown) currentId = lastShown[next.currentSet]?.takeIf { it in shown } ?: shown.firstOrNull()
        updateVisibility()
        flush()
        if (foreground) WatchService.sync(app, watching)
    }

    private fun updateVisibility() {
        if (!foreground) return
        for (c in workspace.columns) {
            val visible = inCurrentSet(c) && (wide || c.id == currentId)
            if (visible || hosts[c.id] != null) host(c).setVisible(visible)
        }
    }

    private fun notice(host: ColumnHost, n: Notice) { host.state.notice = n }

    /** ログイン情報を消す。使ったばかりのプロファイルは OS が消させてくれないので、次に起動したときに本体を消す */
    private fun clearProfile(id: String) {
        val p = ProfileStore.getInstance().getProfile(id) ?: return
        p.cookieManager.removeAllCookies(null)
        p.cookieManager.flush()
        p.webStorage.deleteAllData()
    }

    private fun applyTheme() {
        val mode = when (workspace.settings.theme) {
            Theme.Light -> UiModeManager.MODE_NIGHT_NO
            Theme.Dark -> UiModeManager.MODE_NIGHT_YES
            Theme.System -> UiModeManager.MODE_NIGHT_AUTO
        }
        app.getSystemService(UiModeManager::class.java).setApplicationNightMode(mode)
    }

    /** 画面は `tr` を読み直して変わる。出したままの常駐の通知だけ、出し直す */
    fun applyLanguage() {
        val before = Langs.now
        Langs.follow(workspace.settings.language)
        if (Langs.now == before) return
        workspace = workspace.withDefaultSetNamed()
        WatchService.renamed(app)
    }

    private fun forgetDeletedProfiles() {
        if (store.hasSetAside) return
        val keep = workspace.profiles.map { it.id }.toSet() + workspace.kept.profiles.map { it.text("id") } + Profile.DEFAULT_PROFILE_NAME
        val ps = ProfileStore.getInstance()
        for (name in ps.allProfileNames - keep) {
            try {
                ps.deleteProfile(name)
            } catch (_: IllegalStateException) {
                // まだ使われている。次の起動でまた試す
            }
        }
    }
}
