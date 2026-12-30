package app.snacchi.update

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.IntentSender
import android.content.pm.PackageInstaller
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.IntentCompat
import app.snacchi.BuildConfig
import app.snacchi.tr
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors

sealed interface UpdateState {
    /** 新しい版はない（確かめられなかったときも） */
    data object None : UpdateState
    /** `ask` が真なら、ダイアログで知らせる。その版で「あとで」を押していたら偽 */
    data class Available(val version: Version, val ask: Boolean = false) : UpdateState
    data class Downloading(val version: Version, val percent: Int) : UpdateState

    /** 入れ替える準備はできたが、書きかけの文がある。`install` で続ける */
    data class Draft(val version: Version, val session: Int) : UpdateState

    /** OS に渡した。終わると、OS がアプリを終わらせる */
    data class Installing(val version: Version) : UpdateState
    data class Failed(val version: Version, val message: String) : UpdateState
}

/**
 * アプリの更新（architecture.md §6.1）。新しい版を探し、利用者が押したら APK を取ってきて OS に渡す。
 * `checkDrafts` は書きかけの文があるかを、`whenSaved` は途中の保存が終わるのを待つ。
 */
class Updater(
    private val app: Context,
    private val checkDrafts: ((Boolean) -> Unit) -> Unit,
    private val whenSaved: (() -> Unit) -> Unit,
) {
    var state by mutableStateOf<UpdateState>(UpdateState.None)
        private set
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    private var checkedAt: Long? = null
    private var found: Version? = null
    private val later = LaterFile(File(app.filesDir, "update-later.txt"))

    private class UpdateException(message: String) : Exception(message)

    /** 確かめてよいか。ダイアログの答えを待っている間は、遅れて届いた結果が答えを消さないように、確かめない */
    private val idle get() = state.let { it == UpdateState.None || (it is UpdateState.Available && !it.ask) }

    /** 通知のための常駐があるとアプリは終わらないので、起動時だけでなく、画面を開いたときにも間を置いて確かめる */
    fun check() {
        if (!ENABLED || !idle) return
        val now = SystemClock.elapsedRealtime()
        if (checkedAt?.let { now - it < CHECK_EVERY_MS } == true) return
        checkedAt = now
        worker.execute {
            val newer = try {
                Release.newer(text(Release.LATEST), CURRENT, Release.APK)
            } catch (_: UpdateException) {
                null // リリースがまだない、回数の上限など
            } catch (_: IOException) {
                main.post { checkedAt = null } // つながっていない。次に開いたときにまた試す
                null
            }
            if (newer != null) {
                val ask = later.read() != newer
                main.post { offer(newer, ask) }
            }
        }
    }

    /** 設定の「更新を確認」。見つけたら、ダイアログは出さずに更新のボタンを出す。`answer` は、見つからなかったときと、確かめられなかったときの文を受け取る */
    fun checkNow(answer: (String?) -> Unit) {
        worker.execute {
            var newer: Version? = null
            val text = try {
                if (!ENABLED) throw UpdateException(tr("開発用のビルドでは確認できません", "Development builds can’t check for updates"))
                newer = Release.newer(text(Release.LATEST), CURRENT, Release.APK)
                if (newer == null) tr("最新のバージョンです", "You’re up to date") else null
            } catch (e: UpdateException) {
                tr("確認できませんでした：${e.message}", "Couldn’t check for updates: ${e.message}")
            } catch (e: IOException) {
                tr("確認できませんでした：通信に失敗しました（${e.message}）", "Couldn’t check for updates: Network error (${e.message})")
            }
            main.post {
                newer?.let { offer(it, ask = false) }
                answer(text)
            }
        }
    }

    private fun offer(newer: Version, ask: Boolean) {
        if (!idle) return // 待っている間に、ボタンが押された
        found = newer
        state = UpdateState.Available(newer, ask)
    }

    /** 「あとで」。この版は、もうダイアログで知らせない。更新のボタンは残る */
    fun postpone() {
        val s = state as? UpdateState.Available ?: return
        state = s.copy(ask = false)
        worker.execute { later.write(s.version) }
    }

    fun start() {
        val version = when (val s = state) {
            is UpdateState.Available -> s.version
            is UpdateState.Failed -> s.version
            is UpdateState.None, is UpdateState.Downloading, is UpdateState.Draft, is UpdateState.Installing -> return
        }
        state = UpdateState.Downloading(version, 0)
        worker.execute {
            val session = try {
                download(version)
            } catch (e: UpdateException) {
                return@execute fail(version, e.message.orEmpty())
            } catch (e: IOException) {
                return@execute fail(version, tr("通信か書き込みに失敗しました（${e.message}）", "Network or write error (${e.message})"))
            } catch (e: RuntimeException) {
                return@execute fail(version, refused(e))
            }
            main.post { checkDrafts { draft -> if (draft) state = UpdateState.Draft(version, session) else install(version, session) } }
        }
    }

    /** 書きかけの文が消えてよいと、利用者が答えた */
    fun loseDrafts() = (state as? UpdateState.Draft)?.let { install(it.version, it.session) }

    /** 知らせを閉じる。更新のボタンは残す */
    fun dismiss() {
        when (val s = state) {
            is UpdateState.Available -> state = s.copy(ask = false)
            is UpdateState.Failed -> state = UpdateState.Available(s.version)
            is UpdateState.Draft -> {
                abandonAll()
                state = UpdateState.Available(s.version)
            }
            else -> Unit
        }
    }

    private fun fail(version: Version, message: String) {
        main.post { state = UpdateState.Failed(version, message) }
    }

    /** APK を OS の受け皿に直接書き、`SHA256SUMS.txt` と合ったものだけを残す */
    private fun download(version: Version): Int {
        val expected = Release.checksum(text(Release.assetUrl(version, Release.SUMS)), Release.APK) ?: throw UpdateException(MISMATCH)
        abandonAll()
        val installer = app.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(app.packageName) // ほかのアプリの APK なら、OS が断る
            setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        try {
            installer.openSession(id).use { session ->
                val hash = MessageDigest.getInstance("SHA-256")
                session.openWrite("apk", 0, -1).use { out ->
                    get(Release.assetUrl(version, Release.APK)) { body, total ->
                        var got = 0L
                        var told = 0
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = body.read(buf)
                            if (n < 0) break
                            hash.update(buf, 0, n)
                            out.write(buf, 0, n)
                            got += n
                            if (got > MAX_APK) throw UpdateException(MISMATCH)
                            val percent = if (total > 0) (got * 100 / total).toInt() else 0
                            if (percent != told) {
                                told = percent
                                main.post { state = UpdateState.Downloading(version, percent) }
                            }
                        }
                    }
                    session.fsync(out)
                }
                if (hash.digest().joinToString("") { "%02x".format(it) } != expected) throw UpdateException(MISMATCH)
            }
        } catch (e: Exception) {
            abandon(installer, id)
            throw e
        }
        return id
    }

    /** 使わなかった受け皿を片付ける */
    private fun abandonAll() {
        val installer = app.packageManager.packageInstaller
        installer.mySessions.forEach { abandon(installer, it.sessionId) }
    }

    private fun abandon(installer: PackageInstaller, session: Int) {
        try {
            installer.abandonSession(session)
        } catch (e: RuntimeException) {
            Log.w("snacchi", "abandon failed", e) // OS がもう片付けていた。残っても、あとで OS が片付ける
        }
    }

    /** OS が、APK の受け取りを断った */
    private fun refused(e: RuntimeException): String {
        val why = e.message ?: e.javaClass.simpleName
        return tr("インストールを開始できませんでした（$why）", "Couldn’t start the installation ($why)")
    }

    private fun install(version: Version, session: Int) {
        state = UpdateState.Installing(version)
        whenSaved {
            try {
                app.packageManager.packageInstaller.openSession(session).use { it.commit(result()) }
            } catch (e: IOException) {
                fail(version, tr("インストールを開始できませんでした（${e.message}）", "Couldn’t start the installation (${e.message})"))
            } catch (e: RuntimeException) {
                fail(version, refused(e)) // 時間が経って、OS が片付けていたなど
            }
        }
    }

    /** 結果を書き足してもらうので、書き換えられる形で渡す。行き先は `UpdateReceiver` に決めてある */
    private fun result(): IntentSender =
        PendingIntent.getBroadcast(app, 0, Intent(app, UpdateReceiver::class.java), PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT).intentSender

    /** OS からの返事。うまくいったときは、返事の前にアプリが終わる */
    fun answered(intent: Intent) {
        val version = found ?: return
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        Log.i("snacchi", "update status=$status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
        when (status) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                state = UpdateState.Available(version) // 答えずに離れても、もう一度押せるように
                IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)?.let { app.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            }
            PackageInstaller.STATUS_FAILURE_ABORTED -> state = UpdateState.Available(version) // 利用者がやめた
            PackageInstaller.STATUS_FAILURE_CONFLICT -> state = UpdateState.Failed(version, tr("インストール済みの snacchi と署名が違います。一度アンインストールしてから、インストールし直してください（ログイン状態と設定は消えます）", "This update is signed differently from the installed snacchi. Uninstall snacchi, then install it again. This removes your logins and settings."))
            PackageInstaller.STATUS_FAILURE_STORAGE -> state = UpdateState.Failed(version, tr("端末の空き容量が足りません", "Not enough storage space"))
            else -> state = UpdateState.Failed(version, tr("端末にインストールを拒否されました（$status）", "Your phone refused the installation ($status)"))
        }
    }

    private fun text(url: String): String = get(url) { body, _ -> body.readBytes().decodeToString() }

    /** https から http への移動は、`HttpURLConnection` が辿らない */
    private fun <T> get(url: String, read: (InputStream, Long) -> T): T {
        val at = if (STAND_IN.isEmpty()) URL(url) else URL(STAND_IN + URL(url).path)
        val c = at.openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 15_000
            c.readTimeout = 30_000
            c.setRequestProperty("User-Agent", "snacchi/${BuildConfig.VERSION_NAME}") // GitHub の API は、名乗らない要求を断る
            c.setRequestProperty("Accept-Encoding", "identity")
            if (c.responseCode != 200) throw UpdateException(tr("サーバーが ${c.responseCode} を返しました", "The server returned ${c.responseCode}"))
            return c.inputStream.use { read(it, c.contentLengthLong) }
        } finally {
            c.disconnect()
        }
    }

    private companion object {
        val CURRENT = Version.parse(BuildConfig.VERSION_NAME)!!
        const val CHECK_EVERY_MS = 6 * 60 * 60 * 1000L
        const val MAX_APK = 256L * 1024 * 1024
        val MISMATCH get() = tr("ダウンロードしたファイルが、リリースのものと一致しません", "The downloaded file doesn’t match the release")

        /** 動作確認で GitHub の代わりに使うサーバー（docs/release.md）。配布する版では常に空 */
        const val STAND_IN = BuildConfig.UPDATE_ORIGIN

        /** 開発用のビルドは、代わりのサーバーを指定したときだけ確かめる */
        val ENABLED = !BuildConfig.DEBUG || STAND_IN.isNotEmpty()
    }
}
