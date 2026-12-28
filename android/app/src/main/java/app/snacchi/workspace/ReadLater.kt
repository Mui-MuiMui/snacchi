package app.snacchi.workspace

import app.snacchi.site.PostRef
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject

/**
 * 一覧の 1 件。`account` は、分からないときと、くるっぷでは null。`text` は本文の書き出し。
 * `thumb` は小さな画像のファイル名（`read-later-thumbs/` の中）。`savedAt` は UNIX 時間の秒
 */
@Serializable
data class LaterPost(
    val site: SiteId, val url: String, val account: String?,
    val text: String? = null,
    val thumb: String? = null,
    @SerialName("saved_at") val savedAt: Long,
) {
    companion object {
        /** 投稿の URL が分からなければ null */
        fun of(post: PostRef, text: String?, now: Long): LaterPost? {
            // Chiact で投稿者が分からないときは、サイトの名前が入っている
            val known = post.site != SiteId.Crepu && post.account.isNotEmpty() && post.account != post.site.id
            return LaterPost(post.site, post.url ?: return null, post.account.takeIf { known }, text?.let(::excerpt), null, now)
        }
    }
}

/** 一覧に出すのは 2 行まで。改行と続く空白は 1 つの空白にする */
private const val MAX_TEXT = 200

internal fun excerpt(text: String): String? {
    val line = text.trim().replace(Regex("[\\s\\p{Z}]+"), " ")
    return line.substring(0, line.offsetByCodePoints(0, minOf(MAX_TEXT, line.codePointCount(0, line.length)))).ifEmpty { null }
}

private val LaterJson = Json { ignoreUnknownKeys = true }

/**
 * 「あとで見る」に入れた投稿。新しい順。新しい版が書いたものを消さないように、ファイルの中身のまま持つ。
 * Windows 版の `read_later.rs` と同じ形で、`adapters/fixtures/read-later.json` で突き合わせる
 */
data class ReadLater(private val items: List<JsonElement> = emptyList()) {
    /** この版で読めるものだけ */
    val posts: List<LaterPost> = items.mapNotNull {
        try {
            LaterJson.decodeFromJsonElement<LaterPost>(it)
        } catch (_: IllegalArgumentException) {
            null
        }
    }

    /** 先頭に足す。同じ URL があれば、先頭に移す。画像は、新しく取れるまで前のものを使う */
    fun with(post: LaterPost): ReadLater {
        val old = posts.find { it.url == post.url }?.thumb
        return ReadLater(listOf(LaterJson.encodeToJsonElement(post.copy(thumb = old))) + without(post.url).items)
    }

    fun withThumb(url: String, name: String) = ReadLater(items.map {
        if (it is JsonObject && urlOf(it) == url) JsonObject(it + ("thumb" to JsonPrimitive(name))) else it
    })

    fun without(url: String) = ReadLater(items.filterNot { urlOf(it) == url })

    private fun urlOf(item: JsonElement) = ((item as? JsonObject)?.get("url") as? JsonPrimitive)?.contentOrNull

    fun toJson(): String = WorkspaceJson.encodeToString(JsonElement.serializer(), JsonObject(mapOf("posts" to JsonArray(items))))

    companion object {
        /** 読めなければ `IllegalArgumentException` */
        fun parse(text: String): ReadLater = ReadLater((Json.parseToJsonElement(text).jsonObject["posts"] ?: throw SerializationException("posts")).jsonArray)
    }
}

/** `read-later.json` と、小さな画像の読み書き */
class ReadLaterFile(private val file: File) {
    private val thumbs = file.resolveSibling("read-later-thumbs")

    /** ファイルがなければ空。読めなければ、中身を残すために別名へ移し、`failed` を呼んで空で始める */
    fun load(failed: () -> Unit): ReadLater {
        if (!file.exists()) return ReadLater()
        val error = try {
            return ReadLater.parse(file.readText())
        } catch (e: IOException) {
            e
        } catch (e: IllegalArgumentException) {
            e
        }
        android.util.Log.w("snacchi", "read-later.json", error)
        setAside(file)
        failed()
        return ReadLater()
    }

    fun save(list: ReadLater) = writeAtomically(file, list.toJson())

    fun thumb(name: String) = File(thumbs, File(name).name)

    /** 投稿の画像を置き、ファイル名を返す */
    fun saveThumb(url: String, jpeg: ByteArray): String {
        thumbs.mkdirs()
        return nameOf(url).also { writeAtomically(thumb(it), jpeg) }
    }

    fun removeThumb(url: String) {
        thumb(nameOf(url)).delete()
    }

    /** 投稿の URL から決まるファイル名。`read_later.rs` と同じ */
    private fun nameOf(url: String) =
        MessageDigest.getInstance("SHA-256").digest(url.toByteArray()).take(16).joinToString("", postfix = ".jpg") { "%02x".format(it) }
}
