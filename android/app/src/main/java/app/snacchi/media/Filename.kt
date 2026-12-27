package app.snacchi.media

import app.snacchi.tr
import app.snacchi.workspace.SiteId

/** ファイル名の組み立て。決まりは `desktop/src-tauri/src/media/filename.rs` と同じ（`adapters/fixtures/filename-cases.json` で突き合わせる） */
data class FilenameVars(
    val site: SiteId,
    val account: String,
    val postId: String,
    val mediaId: String?,
    /** 投稿内の連番（1 から） */
    val n: Int,
    /** `YYYYMMDD` */
    val date: String,
    val ext: String,
)

class TemplateException(val code: String, message: String) : Exception(message)

private const val MAX_STEM = 150
private const val FORBIDDEN = "\\/:*?\"<>|"
private val RESERVED = setOf("CON", "PRN", "AUX", "NUL") + (1..9).flatMap { listOf("COM$it", "LPT$it") }

/** 投稿の中の画像が同じ名前になる形式も受け付けない（2 枚目からが「保存済み」になるため） */
fun validateTemplate(template: String) {
    renderFilename(template, FilenameVars(SiteId.X, "a", "1", "m", 1, "20000101", "jpg"))
    if ("{mediaId}" in template || ("{postId}" in template && "{n}" in template)) return
    throw TemplateException("same_name", tr("画像ごとに違う名前になるように、{mediaId} か、{postId} と {n} の両方を入れてください", "add {mediaId}, or both {postId} and {n}, so that each image gets its own name"))
}

/** 1.0.1 までは、投稿の中の画像が同じ名前になる形式も保存できた。`{mediaId}` を足して使えるようにする */
fun settleTemplate(template: String): String = try {
    validateTemplate(template)
    template
} catch (e: TemplateException) {
    if (e.code == "same_name") template + "_{mediaId}" else template
}

/** `/` 区切りの相対パス。最後が拡張子つきのファイル名 */
fun renderFilename(template: String, vars: FilenameVars): String {
    // 規則の / だけが区切り。変数の値の / は _ にする
    val segments = mutableListOf(StringBuilder())
    var i = 0
    while (i < template.length) {
        when (val c = template[i]) {
            '}' -> throw TemplateException("stray_brace", tr("対応する { のない } があります", "} has no matching {"))
            '{' -> {
                val end = template.indexOf('}', i)
                if (end < 0) throw TemplateException("unclosed", tr("{ が閉じられていません", "{ is never closed"))
                segments.last().append(sanitize(value(template.substring(i + 1, end), vars)))
                i = end
            }
            '/' -> segments.add(StringBuilder())
            else -> segments.last().append(sanitize(c.toString()))
        }
        i++
    }
    val out = segments.mapIndexed { at, s ->
        finish(s.toString()) ?: throw if (at == segments.lastIndex) {
            TemplateException("empty", tr("ファイル名が空になります", "the file name would be empty"))
        } else {
            TemplateException("bad_folder", tr("フォルダ名が空になります（先頭の / や //、. や .. は使えません）", "a folder name would be empty (a leading /, //, . and .. aren’t allowed)"))
        }
    }
    val ext = vars.ext.filter { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }
    return out.joinToString("/") + if (ext.isEmpty()) "" else ".$ext"
}

private fun value(name: String, v: FilenameVars): String = when (name) {
    "site" -> v.site.id
    "account" -> v.account
    "postId" -> v.postId
    "mediaId" -> v.mediaId ?: "${v.postId}_${v.n}"
    "n" -> v.n.toString()
    "date" -> v.date
    else -> throw TemplateException("unknown_variable", tr("不明な変数 {$name} です", "unknown variable {$name}"))
}

private fun sanitize(s: String): String = buildString { s.forEach { append(if (it.isISOControl() || it in FORBIDDEN) '_' else it) } }

private fun finish(raw: String): String? {
    val cut = if (raw.codePointCount(0, raw.length) > MAX_STEM) raw.substring(0, raw.offsetByCodePoints(0, MAX_STEM)) else raw
    val seg = cut.trimEnd('.', ' ')
    if (seg.isEmpty()) return null
    return if (seg.substringBefore('.').uppercase() in RESERVED) "_$seg" else seg
}
