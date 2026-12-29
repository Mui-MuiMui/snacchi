package app.snacchi.workspace

import kotlin.io.encoding.Base64

/**
 * 利用者が選んだカラムのアイコン（architecture.md §4.2）。
 *
 * 画像そのものを、小さな WebP の data URL で持つ。ファイルの場所を持つと、書き出した設定を別の端末で読んだときや、
 * 元の画像を消したときに出せなくなる。決まりは Windows 版（`icon.rs`）と同じで、`adapters/fixtures/column-icons.json` で突き合わせる
 */
internal const val ICON_PREFIX = "data:image/webp;base64,"

/** 128 px の WebP は、細かい写真でも 20 KB ほど */
private const val MAX_ICON_CHARS = 64 * 1024

/** 小さなデータでも、開くと大きな画像がある */
private const val MAX_ICON_SIDE = 512

fun isIcon(icon: String): Boolean {
    if (icon.length > MAX_ICON_CHARS || !icon.startsWith(ICON_PREFIX)) return false
    val bytes = runCatching { Base64.Default.decode(icon.substring(ICON_PREFIX.length)) }.getOrNull() ?: return false
    val (width, height) = webpSize(bytes) ?: return false
    return width in 1..MAX_ICON_SIDE && height in 1..MAX_ICON_SIDE
}

/** 先頭に書かれている大きさ。WebP でなければ null */
private fun webpSize(b: ByteArray): Pair<Int, Int>? {
    if (b.size < 30) return null
    fun tag(at: Int) = String(b, at, 4, Charsets.ISO_8859_1)
    fun number(at: Int, len: Int) = (len - 1 downTo 0).fold(0) { n, i -> (n shl 8) or (b[at + i].toInt() and 0xff) }
    if (tag(0) != "RIFF" || tag(8) != "WEBP") return null
    return when (tag(12)) {
        "VP8 " -> (number(26, 2) and 0x3fff) to (number(28, 2) and 0x3fff)
        "VP8L" -> number(21, 4).let { ((it and 0x3fff) + 1) to ((it ushr 14 and 0x3fff) + 1) }
        "VP8X" -> (number(24, 3) + 1) to (number(27, 3) + 1)
        else -> null
    }
}
