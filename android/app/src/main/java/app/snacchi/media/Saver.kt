package app.snacchi.media

import android.webkit.WebSettings
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.ThumbnailUtils
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.webkit.WebView
import androidx.webkit.ProfileStore
import app.snacchi.site.ColumnHost
import app.snacchi.site.MediaKind
import app.snacchi.site.MediaRef
import app.snacchi.site.Notice
import app.snacchi.site.PostRef
import app.snacchi.site.Progress
import app.snacchi.site.unquote
import app.snacchi.tr
import app.snacchi.workspace.Settings
import app.snacchi.workspace.SiteId
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.io.OutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.io.encoding.Base64
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** 転送先。許したホスト（サブドメインも含む）の外と、https でないものは null */
internal fun redirectTarget(from: URL, location: String?, hosts: List<String>): URL? {
    val to = location?.let { runCatching { URL(from, it) }.getOrNull() } ?: return null
    return to.takeIf { it.protocol == "https" && hosts.any { h -> it.host == h || it.host.endsWith(".$h") } }
}

internal class SaveException(message: String) : Exception(message)

/** ほかのスレッドの結果を待つ。失敗と時間切れは、保存の失敗にする */
internal fun <T> await(result: CompletableFuture<T>, limitMs: Long): T = try {
    result.get(limitMs, TimeUnit.MILLISECONDS)
} catch (e: ExecutionException) {
    throw SaveException(e.cause?.message ?: tr("不明なエラーが発生しました", "unknown error"))
} catch (_: TimeoutException) {
    throw SaveException(tr("応答がありません", "no response"))
}

/** 画像と動画を、設定の保存先に保存する（`Destination`）。取り方と形式の変換は Windows 版と同じ決まり */
class Saver(private val app: Context) {
    private val worker = Executors.newSingleThreadExecutor()

    /** いいねした投稿の保存。1 件ずつ、間をあける。手で頼んだ保存を待たせないように、別のスレッドにする */
    private val likedWorker = Executors.newSingleThreadExecutor()
    private var likedFetched = 0L
    private val userAgent by lazy { WebSettings.getDefaultUserAgent(app) }
    private val main = Handler(Looper.getMainLooper())

    private companion object {
        const val MAX_REDIRECTS = 3

        /** 一覧に出す大きさ（72 dp）の 3 倍ほど */
        const val THUMB_PX = 240
        val UNWRITABLE get() = tr("保存先のフォルダに書き込めません。設定で選び直してください", "Can’t write to the save folder. Choose it again in Settings.")
    }

    /** 頼まれている保存がすべて終わってから、メインスレッドで呼ぶ */
    fun whenDone(then: () -> Unit) = worker.execute { likedWorker.execute { main.post(then) } }

    fun save(host: ColumnHost, post: PostRef, media: List<MediaRef>, settings: Settings, liked: Boolean = false) {
        val profile = host.column.profile
        (if (liked) likedWorker else worker).execute {
            var saved = 0
            var lastName = ""
            val result = try {
                val to = Destination.of(app.contentResolver, settings.saveRoot)
                for (m in media) {
                    val toPng = m.kind == MediaKind.Image && (m.ext == "webp" || m.ext == "avif")
                    val path = renderFilename(
                        settings.filenameTemplate,
                        FilenameVars(
                            post.site, post.account, post.postId, m.mediaId, m.index + 1,
                            LocalDate.now().format(DateTimeFormatter.BASIC_ISO_DATE), if (toPng) "png" else m.ext,
                        ),
                    )
                    lastName = path.substringAfterLast('/')
                    if (store(to, host, profile, post, m, path, toPng, liked)) saved++
                }
                Notice(summary(media.size, saved, lastName))
            } catch (e: TemplateException) {
                Notice(tr("ファイル名の形式が使えません（${e.message}）", "This file name format can’t be used (${e.message})"), failed = true)
            } catch (e: SaveException) {
                Notice(tr("保存できませんでした：${e.message}：$lastName", "Couldn’t save $lastName: ${e.message}"), failed = true)
            } catch (_: SecurityException) {
                // 許可が取り消された、フォルダが消えた、SD カードが抜かれたなど
                Notice(UNWRITABLE, failed = true)
            } catch (_: FileNotFoundException) {
                Notice(UNWRITABLE, failed = true)
            } catch (_: IllegalArgumentException) {
                Notice(UNWRITABLE, failed = true)
            } catch (e: IOException) {
                Notice(tr("保存できませんでした：通信か書き込みに失敗しました（${e.message}）：$lastName", "Couldn’t save $lastName: network or write error (${e.message})"), failed = true)
            } catch (e: RuntimeException) {
                // 保存先のアプリや OS が断ったとき
                val why = e.message ?: e.javaClass.simpleName
                Notice(tr("保存できませんでした：$why：$lastName", "Couldn’t save $lastName: $why"), failed = true)
            }
            main.post {
                host.state.progress = null
                host.state.notice = result
            }
        }
    }

    /** 「あとで見る」の一覧に出す小さな画像を 1 回だけ取り、正方形に切った JPEG を `done` に渡す（メインスレッド）。取れなければ何もしない */
    fun thumb(host: ColumnHost, post: PostRef, url: String, done: (ByteArray) -> Unit) {
        val profile = host.column.profile
        worker.execute {
            val jpeg = try {
                val bytes = if (post.site == SiteId.Pommu) fetchInPage(host, url)
                else java.io.ByteArrayOutputStream().also { download(profile, post, MediaRef(MediaKind.Image, 0, null, url, ""), it) { _, _ -> } }.toByteArray()
                shrink(bytes)
            } catch (e: Exception) {
                android.util.Log.w("snacchi", "thumb", e)
                null
            }
            if (jpeg != null) main.post { done(jpeg) }
        }
    }

    private fun shrink(bytes: ByteArray): ByteArray? {
        val full = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
        val small = ThumbnailUtils.extractThumbnail(full, THUMB_PX, THUMB_PX)
        return java.io.ByteArrayOutputStream().also { small.compress(Bitmap.CompressFormat.JPEG, 80, it) }.toByteArray()
    }

    /** いいねした投稿の保存で、前に取りに行ってから決まった間があくまで待つ */
    private fun waitForTurn(site: SiteId) {
        val rest = likedFetched + site.likedSaveIntervalMs - SystemClock.elapsedRealtime()
        if (likedFetched > 0 && rest > 0) Thread.sleep(rest)
        likedFetched = SystemClock.elapsedRealtime()
    }

    /** 保存したら true、同じ名前がすでにあれば false */
    private fun store(to: Destination, host: ColumnHost, profile: String, post: PostRef, m: MediaRef, path: String, toPng: Boolean, liked: Boolean): Boolean {
        val video = m.kind == MediaKind.Video
        if (to.exists(path, video)) return false
        if (liked) waitForTurn(post.site)

        // Pommu の CDN は、ブラウザ以外からの取得を断る。カラムのページに取らせる
        val viaPage = post.site == SiteId.Pommu && !video
        val bytes = when {
            viaPage -> fetchInPage(host, m.url)
            toPng -> java.io.ByteArrayOutputStream().also { download(profile, post, m, it) {_, _ -> } }.toByteArray()
            else -> null
        }
        val name = path.substringAfterLast('/')
        val progress: (Long, Long?) -> Unit = { got, total -> if (video) main.post { host.state.progress = Progress(name, got, total) } }
        if (video && Hls.isPlaylist(m.url)) return storeHls(to, profile, post, m, path) { progress(it, null) }
        val resolver = app.contentResolver
        val uri = to.create(path, video)
        try {
            (resolver.openOutputStream(uri) ?: throw SaveException(tr("保存先に書き込めません", "can’t write to the save folder"))).use { out ->
                when {
                    bytes == null -> download(profile, post, m, out, progress)
                    toPng -> writePng(bytes, out)
                    else -> out.write(bytes)
                }
            }
            to.finish(uri)
        } catch (e: Exception) {
            to.discard(uri)
            throw e
        }
        return true
    }

    /** 断片を順に取ってつなぎ、mp4 に詰め替える。全体の大きさは、取り終えるまで分からない */
    private fun storeHls(to: Destination, profile: String, post: PostRef, m: MediaRef, path: String, onProgress: (Long) -> Unit): Boolean {
        val list = java.io.ByteArrayOutputStream().also { download(profile, post, m, it) { _, _ -> } }.toString("UTF-8")
        val segments = Hls.segments(m.url, list) ?: throw SaveException(tr("対応していない配信形式です", "unsupported streaming format"))
        val ts = File.createTempFile("video", ".ts", app.cacheDir)
        try {
            ts.outputStream().use { out ->
                for (url in segments) {
                    val done = out.channel.position()
                    download(profile, post, m.copy(url = url), out) { got, _ -> onProgress(done + got) }
                }
            }
            val uri = to.create(path, true)
            try {
                (app.contentResolver.openFileDescriptor(uri, "rw") ?: throw SaveException(tr("保存先に書き込めません", "can’t write to the save folder"))).use { Hls.toMp4(ts, it.fileDescriptor) }
                to.finish(uri)
            } catch (e: IllegalStateException) {
                to.discard(uri)
                throw SaveException(tr("動画を mp4 に変換できませんでした（${e.message}）", "couldn’t convert the video to MP4 (${e.message})"))
            } catch (e: Exception) {
                to.discard(uri)
                throw e
            }
        } finally {
            ts.delete()
        }
        return true
    }

    private fun writePng(bytes: ByteArray, out: OutputStream) {
        val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: throw SaveException(tr("画像を PNG に変換できませんでした", "couldn’t convert the image to PNG"))
        try {
            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) throw SaveException(tr("画像を PNG に変換できませんでした", "couldn’t convert the image to PNG"))
        } finally {
            bitmap.recycle()
        }
    }

    /** 転送は、サイトごとに決めたホストへだけついていく。Cookie と Referer は転送先に送らない */
    private fun connect(profile: String, post: PostRef, url: String): HttpURLConnection {
        val cookie = onMain { ProfileStore.getInstance().getProfile(profile)?.cookieManager?.getCookie(url) }
        var c = open(URL(url))
        c.setRequestProperty("Referer", post.url ?: post.site.home.orEmpty())
        if (cookie != null) c.setRequestProperty("Cookie", cookie)
        repeat(MAX_REDIRECTS) {
            val next = redirectTarget(c.url, c.getHeaderField("Location"), post.site.mediaRedirectHosts)
            if (c.responseCode !in 300..399 || next == null) return c
            c.disconnect()
            c = open(next)
        }
        return c
    }

    private fun open(url: URL) = (url.openConnection() as HttpURLConnection).apply {
        instanceFollowRedirects = false
        connectTimeout = 15_000
        readTimeout = 30_000
        setRequestProperty("Accept-Encoding", "identity")
        // Misskey.io の画像の中継は、ブラウザーでないと、もとのサーバーへ転送する
        setRequestProperty("User-Agent", userAgent)
    }

    private fun download(profile: String, post: PostRef, m: MediaRef, out: OutputStream, onProgress: (Long, Long?) -> Unit) {
        var c = connect(profile, post, m.url)
        if (c.responseCode != 200 && m.fallbackUrl != null) {
            c.disconnect()
            c = connect(profile, post, m.fallbackUrl)
        }
        try {
            if (c.responseCode != 200) throw SaveException(tr("サーバーが ${c.responseCode} を返しました", "the server returned ${c.responseCode}"))
            val total = c.contentLengthLong.takeIf { it >= 0 }
            var got = 0L
            var told = 0L
            val buf = ByteArray(64 * 1024)
            c.inputStream.use { body ->
                while (true) {
                    val n = body.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    got += n
                    val now = System.nanoTime()
                    if (now - told > 150_000_000) {
                        told = now
                        onProgress(got, total)
                    }
                }
            }
            if (total != null && total != got) throw SaveException(tr("通信が途中で切れました", "the connection was interrupted"))
        } finally {
            c.disconnect()
        }
    }

    /** ページの `fetch` で取らせる。`evaluateJavascript` は Promise を待てないので、結果を置かせて読みに行く */
    private fun fetchInPage(host: ColumnHost, url: String): ByteArray {
        val key = "__snacchi_fetch_${System.nanoTime()}"
        val start = "(() => { const done = (v) => { window['$key'] = JSON.stringify(v); };" +
            "fetch(${Json.encodeToString(url)}, { credentials: 'same-origin', redirect: 'error' }).then(async (r) => {" +
            "if (r.status !== 200) return done({ status: String(r.status) });" +
            "const f = new FileReader(); f.onload = () => done({ body: String(f.result).split(',')[1] ?? '' });" +
            "f.onerror = () => done({ error: 'read' }); f.readAsDataURL(await r.blob()); }).catch((e) => done({ error: String(e) })); return true; })()"
        val web = onMain { host.web } ?: throw SaveException(tr("カラムのページが開いていません", "the column’s page isn’t open"))
        if (evaluate(web, start) != "true") throw SaveException(tr("ページでダウンロードを開始できませんでした", "couldn’t start the download in the page"))
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(60)
        while (System.nanoTime() < deadline) {
            Thread.sleep(150)
            val raw = evaluate(web, "(() => { const v = window['$key']; if (v === undefined) return null; delete window['$key']; return v; })()")
            if (raw == null || raw == "null") continue
            val o = Json.parseToJsonElement(unquote(raw)).jsonObject
            o["body"]?.jsonPrimitive?.contentOrNull?.let { return Base64.decode(it) }
            o["status"]?.jsonPrimitive?.contentOrNull?.let { throw SaveException(tr("サーバーが $it を返しました", "the server returned $it")) }
            throw SaveException(tr("ページから取得できませんでした", "couldn’t get it from the page"))
        }
        throw SaveException(tr("応答がありません", "no response"))
    }

    private fun evaluate(web: WebView, js: String): String? {
        val f = CompletableFuture<String?>()
        main.post { web.evaluateJavascript(js) { f.complete(it) } }
        return try {
            f.get(10, TimeUnit.SECONDS)
        } catch (_: TimeoutException) {
            null
        }
    }

    private fun <T> onMain(block: () -> T): T {
        val f = CompletableFuture<T>()
        main.post { try { f.complete(block()) } catch (e: Exception) { f.completeExceptionally(e) } }
        return await(f, 10_000)
    }

    private fun summary(total: Int, saved: Int, name: String) = when {
        total == 1 && saved == 1 -> tr("保存しました：$name", "Saved: $name")
        total == 1 -> tr("保存済みです：$name", "Already saved: $name")
        saved == total -> tr("$saved 件を保存しました", "Saved $saved files")
        else -> tr("$saved 件を保存しました（${total - saved} 件は保存済み）", "Saved $saved new, ${total - saved} already saved")
    }
}
