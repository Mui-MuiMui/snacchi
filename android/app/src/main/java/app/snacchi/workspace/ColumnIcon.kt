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

fun isIcon(icon: String): Boolean {
    if (icon.length > MAX_ICON_CHARS || !icon.startsWith(ICON_PREFIX)) return false
    val bytes = runCatching { Base64.Default.decode(icon.substring(ICON_PREFIX.length)) }.getOrNull() ?: return false
    fun holds(at: Int, tag: String) = bytes.size >= at + tag.length && tag.indices.all { bytes[at + it] == tag[it].code.toByte() }
    return holds(0, "RIFF") && holds(8, "WEBP")
}
