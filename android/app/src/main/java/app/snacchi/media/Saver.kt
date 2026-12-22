package app.snacchi.media

import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.webkit.WebView
import androidx.webkit.ProfileStore
import app.snacchi.site.ColumnHost
import app.snacchi.site.MediaKind
import app.snacchi.site.MediaRef
import app.snacchi.site.Notice
import app.snacchi.site.PostRef
import app.snacchi.site.Progress
import app.snacchi.site.unquote
import app.snacchi.workspace.SiteId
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

/** 画像と動画を、ピクチャの `snacchi` に保存する（MediaStore）。取り方と形式の変換は Windows 版と同じ決まり */
class Saver(private val app: Context) {
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    private class SaveException(message: String) : Exception(message)

    fun save(host: ColumnHost, post: PostRef, media: List<MediaRef>, template: String) {
        val profile = host.column.profile
        worker.execute {
            var saved = 0
            var lastName = ""
            val result = try {
                for (m in media) {
                    val toPng = m.kind == MediaKind.Image && (m.ext == "webp" || m.ext == "avif")
                    val path = renderFilename(
                        template,
                        FilenameVars(
                            post.site, post.account, post.postId, m.mediaId, m.index + 1,
                            LocalDate.now().format(DateTimeFormatter.BASIC_ISO_DATE), if (toPng) "png" else m.ext,
                        ),
                    )
                    lastName = path.substringAfterLast('/')
                    if (store(host, profile, post, m, path, toPng)) saved++
                }
                Notice(summary(media.size, saved, lastName))
            } catch (e: TemplateException) {
                Notice("ファイル名の規則が使えません（${e.message}）", failed = true)
            } catch (e: SaveException) {
                Notice("保存できませんでした：${e.message}：$lastName", failed = true)
            } catch (e: IOException) {
                Notice("保存できませんでした：通信か書き込みに失敗しました（${e.message}）：$lastName", failed = true)
            }
            main.post {
                host.state.progress = null
                host.state.notice = result
            }
        }
    }

    /** 保存したら true、同じ名前がすでにあれば false */
    private fun store(host: ColumnHost, profile: String, post: PostRef, m: MediaRef, path: String, toPng: Boolean): Boolean {
        val video = m.kind == MediaKind.Video
        val collection = if (video) {
            MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        } else {
            MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        }
        val folder = listOf(Environment.DIRECTORY_PICTURES, "snacchi", path.substringBeforeLast('/', "")).filter { it.isNotEmpty() }.joinToString("/") + "/"
        val name = path.substringAfterLast('/')
        if (exists(collection, folder, name)) return false

        // Pommu の CDN は、ブラウザ以外からの取得を断る。カラムのページに取らせる
        val viaPage = post.site == SiteId.Pommu && !video
        val bytes = when {
            viaPage -> fetchInPage(host, m.url)
            toPng -> java.io.ByteArrayOutputStream().also { download(profile, post, m, it) {_, _ -> } }.toByteArray()
            else -> null
        }
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.RELATIVE_PATH, folder)
            put(MediaStore.MediaColumns.MIME_TYPE, mime(name))
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val resolver = app.contentResolver
        val uri = resolver.insert(collection, values) ?: throw SaveException("保存先に書けません")
        try {
            (resolver.openOutputStream(uri) ?: throw SaveException("保存先に書けません")).use { out ->
                when {
                    bytes == null -> download(profile, post, m, out) { got, total ->
                        if (video) main.post { host.state.progress = Progress(name, got, total) }
                    }
                    toPng -> writePng(bytes, out)
                    else -> out.write(bytes)
                }
            }
            resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            resolver.delete(uri, null, null)
            throw e
        }
        return true
    }

    /** 自分が保存したものの中に、同じ名前があるか */
    private fun exists(collection: Uri, folder: String, name: String): Boolean {
        val where = "${MediaStore.MediaColumns.RELATIVE_PATH} = ? AND ${MediaStore.MediaColumns.DISPLAY_NAME} = ?"
        return app.contentResolver.query(collection, arrayOf(MediaStore.MediaColumns._ID), where, arrayOf(folder, name), null)
            ?.use { it.moveToFirst() && ContentUris.withAppendedId(collection, it.getLong(0)) != Uri.EMPTY } ?: false
    }

    private fun writePng(bytes: ByteArray, out: OutputStream) {
        val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: throw SaveException("画像を PNG に変えられませんでした")
        try {
            if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)) throw SaveException("画像を PNG に変えられませんでした")
        } finally {
            bitmap.recycle()
        }
    }

    /** リダイレクトは辿らない。Cookie を別のホストへ送らないため */
    private fun download(profile: String, post: PostRef, m: MediaRef, out: OutputStream, onProgress: (Long, Long?) -> Unit) {
        val cookie = onMain { ProfileStore.getInstance().getProfile(profile)?.cookieManager?.getCookie(m.url) }
        val c = URL(m.url).openConnection() as HttpURLConnection
        try {
            c.instanceFollowRedirects = false
            c.connectTimeout = 15_000
            c.readTimeout = 30_000
            c.setRequestProperty("Referer", post.url)
            c.setRequestProperty("Accept-Encoding", "identity")
            if (cookie != null) c.setRequestProperty("Cookie", cookie)
            if (c.responseCode != 200) throw SaveException("サーバーが ${c.responseCode} を返しました")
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
            if (total != null && total != got) throw SaveException("途中で切れました")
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
        val web = onMain { host.web } ?: throw SaveException("カラムのページが開いていません")
        if (evaluate(web, start) != "true") throw SaveException("ページに頼めませんでした")
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(60)
        while (System.nanoTime() < deadline) {
            Thread.sleep(150)
            val raw = evaluate(web, "(() => { const v = window['$key']; if (v === undefined) return null; delete window['$key']; return v; })()")
            if (raw == null || raw == "null") continue
            val o = Json.parseToJsonElement(unquote(raw)).jsonObject
            o["body"]?.jsonPrimitive?.contentOrNull?.let { return Base64.decode(it) }
            o["status"]?.jsonPrimitive?.contentOrNull?.let { throw SaveException("サーバーが $it を返しました") }
            throw SaveException("ページから取れませんでした")
        }
        throw SaveException("応答がありません")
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
        return try {
            f.get(10, TimeUnit.SECONDS)
        } catch (e: ExecutionException) {
            throw SaveException(e.cause?.message ?: "失敗しました")
        }
    }

    private fun mime(name: String) = when (name.substringAfterLast('.').lowercase()) {
        "png" -> "image/png"
        "gif" -> "image/gif"
        "webp" -> "image/webp"
        "mp4" -> "video/mp4"
        else -> "image/jpeg"
    }

    private fun summary(total: Int, saved: Int, name: String) = when {
        total == 1 && saved == 1 -> "保存しました：$name"
        total == 1 -> "保存済みです：$name"
        saved == total -> "$saved 件を保存しました"
        else -> "$saved 件を保存しました（${total - saved} 件は保存済み）"
    }
}
