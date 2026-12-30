package app.snacchi.media

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.graphics.RectF
import android.net.Uri
import android.util.Log
import androidx.core.graphics.createBitmap
import app.snacchi.workspace.ICON_PREFIX
import app.snacchi.workspace.isIcon
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import kotlin.io.encoding.Base64
import kotlin.math.roundToInt

/** カラムのアイコンを作る。通信と画像の処理をするので、メインスレッドから呼ばない */

private const val ICON_PX = 128
private const val MAX_FETCH_BYTES = 2 * 1024 * 1024
private const val MAX_REDIRECTS = 3
private const val TIMEOUT_MS = 8_000

/** 読み込むときに使う大きさの上限。とても細長い画像で、縮小したあとも大きくならないように */
private const val MAX_DECODE_PX = 4096

/** 画素がこれより多い画像は読まない。2 億画素のカメラの写真は通る */
private const val MAX_PIXELS = 256_000_000L

/** 選んだ画像から作る。中央を正方形に切る。作れなければ null */
fun iconFromImage(resolver: ContentResolver, uri: Uri): String? = makeIcon(ImageDecoder.createSource(resolver, uri), crop = true)

/** ページが指定しているアイコンを順に試し、最初に読めたものから作る。全体を入れる。どれも読めなければ null */
fun iconFromSite(candidates: List<String>, userAgent: String): String? = candidates.firstNotNullOfOrNull { url ->
    if (isSvg(url)) return@firstNotNullOfOrNull null // Android は SVG を画像として読めない
    try {
        val bytes = if (url.startsWith("data:", ignoreCase = true)) dataImage(url) else fetch(url, userAgent)
        bytes?.let { makeIcon(ImageDecoder.createSource(ByteBuffer.wrap(it)), crop = false) }
    } catch (e: Exception) {
        Log.w("snacchi", "site icon", e)
        null
    } catch (e: OutOfMemoryError) {
        Log.w("snacchi", "site icon", e)
        null
    }
}

internal fun isSvg(url: String): Boolean =
    if (url.startsWith("data:", ignoreCase = true)) url.startsWith("data:image/svg", ignoreCase = true)
    else url.substringBefore('#').substringBefore('?').endsWith(".svg", ignoreCase = true)

/** base64 の `data:image/` の中身。ほかの形と、大きすぎるものは null */
internal fun dataImage(url: String): ByteArray? {
    val head = url.substringBefore(',', "")
    if (!head.startsWith("data:image/", ignoreCase = true) || !head.endsWith(";base64", ignoreCase = true)) return null
    val bytes = runCatching { Base64.Default.decode(url.substring(head.length + 1)) }.getOrNull()
    return bytes?.takeIf { it.size <= MAX_FETCH_BYTES }
}

/** 転送先。https でないものと、ユーザー名の付いたものは null */
internal fun iconRedirect(from: URL, location: String?): URL? {
    val to = location?.let { runCatching { URL(from, it) }.getOrNull() } ?: return null
    return to.takeIf { it.protocol == "https" && it.userInfo == null }
}

/** Cookie と参照元は送らない */
private fun fetch(address: String, userAgent: String): ByteArray? {
    val end = System.nanoTime() + TIMEOUT_MS * 1_000_000L
    var url = URL(address).takeIf { it.protocol == "https" && it.userInfo == null } ?: return null
    repeat(MAX_REDIRECTS + 1) {
        if (System.nanoTime() > end) return null
        val c = url.openConnection() as HttpURLConnection
        try {
            c.instanceFollowRedirects = false
            c.connectTimeout = TIMEOUT_MS
            c.readTimeout = TIMEOUT_MS
            c.setRequestProperty("User-Agent", userAgent)
            when (c.responseCode) {
                HttpURLConnection.HTTP_OK ->
                    return c.inputStream.use { readUntil(it, end) }
                301, 302, 303, 307, 308 -> url = iconRedirect(url, c.getHeaderField("Location")) ?: return null
                else -> return null
            }
        } finally {
            c.disconnect()
        }
    }
    return null
}

/** 少しずつ送り続けるサーバーを待ち続けないように、全体の時間も限る。間に合わないか、大きすぎれば null */
internal fun readUntil(input: InputStream, endNanos: Long): ByteArray? {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(8192)
    while (true) {
        val n = input.read(buffer)
        if (n < 0) return out.toByteArray()
        out.write(buffer, 0, n)
        if (out.size() > MAX_FETCH_BYTES || System.nanoTime() > endNanos) return null
    }
}

/** アイコンの正方形（一辺 `ICON_PX`）の中で、画像を描く範囲。`crop` ならはみ出させて埋め、そうでなければ全体を入れる */
internal data class IconPlace(val left: Float, val top: Float, val width: Float, val height: Float)

internal fun iconPlace(width: Int, height: Int, crop: Boolean): IconPlace {
    val scale = ICON_PX.toFloat() / if (crop) minOf(width, height) else maxOf(width, height)
    val w = width * scale
    val h = height * scale
    return IconPlace((ICON_PX - w) / 2, (ICON_PX - h) / 2, w, h)
}

/** 向き（EXIF）は `ImageDecoder` が直す。大きな画像は、縮小しながら読む */
private fun makeIcon(source: ImageDecoder.Source, crop: Boolean): String? {
    lateinit var place: IconPlace
    val image = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
        val (width, height) = info.size.width to info.size.height
        require(width.toLong() * height <= MAX_PIXELS)
        place = iconPlace(width, height, crop)
        val shrink = minOf(1f, MAX_DECODE_PX / maxOf(place.width, place.height))
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        decoder.setTargetSize((place.width * shrink).roundToInt().coerceAtLeast(1), (place.height * shrink).roundToInt().coerceAtLeast(1))
    }
    val square = createBitmap(ICON_PX, ICON_PX)
    val target = RectF(place.left, place.top, place.left + place.width, place.top + place.height)
    Canvas(square).drawBitmap(image, null, target, Paint(Paint.FILTER_BITMAP_FLAG))
    val webp = ByteArrayOutputStream().also { square.compress(Bitmap.CompressFormat.WEBP_LOSSY, 90, it) }.toByteArray()
    return (ICON_PREFIX + Base64.Default.encode(webp)).takeIf(::isIcon)
}
