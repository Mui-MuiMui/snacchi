package app.snacchi.workspace

import app.snacchi.site.PostRef
import java.io.File
import java.io.IOException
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

/** 一覧の 1 件。本文と画像は持たない。`account` は、分からないときと、URL だけを扱うくるっぷでは null。`savedAt` は UNIX 時間の秒 */
@Serializable
data class LaterPost(val site: SiteId, val url: String, val account: String?, @SerialName("saved_at") val savedAt: Long) {
    companion object {
        /** 投稿の URL が分からなければ null */
        fun of(post: PostRef, now: Long): LaterPost? {
            // Chiact で投稿者が分からないときは、サイトの名前が入っている
            val known = post.site != SiteId.Crepu && post.account.isNotEmpty() && post.account != post.site.id
            return LaterPost(post.site, post.url ?: return null, post.account.takeIf { known }, now)
        }
    }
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

    /** 先頭に足す。同じ URL があれば、先頭に移す */
    fun with(post: LaterPost) = ReadLater(listOf(LaterJson.encodeToJsonElement(post)) + without(post.url).items)

    fun without(url: String) = ReadLater(items.filterNot { ((it as? JsonObject)?.get("url") as? JsonPrimitive)?.contentOrNull == url })

    fun toJson(): String = WorkspaceJson.encodeToString(JsonElement.serializer(), JsonObject(mapOf("posts" to JsonArray(items))))

    companion object {
        /** 読めなければ `IllegalArgumentException` */
        fun parse(text: String): ReadLater = ReadLater((Json.parseToJsonElement(text).jsonObject["posts"] ?: throw SerializationException("posts")).jsonArray)
    }
}

/** `read-later.json` の読み書き */
class ReadLaterFile(private val file: File) {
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
}
