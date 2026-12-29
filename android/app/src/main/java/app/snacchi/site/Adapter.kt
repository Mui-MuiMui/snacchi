package app.snacchi.site

import app.snacchi.workspace.SiteId
import java.net.URI
import java.net.URISyntaxException
import java.net.URL
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/** アダプタが返す値の型（`adapters/src/protocol.ts`）と、その検査。ページの中で作られた値なので信用しない */
@Serializable
enum class MediaKind {
    @SerialName("image") Image,
    @SerialName("video") Video,
}

@Serializable
data class MediaRef(
    val kind: MediaKind, val index: Int, val mediaId: String?, val url: String, val ext: String,
    /** `url` がエラーのときに取る先 */
    val fallbackUrl: String? = null,
)

@Serializable
data class PostRef(
    val site: SiteId, val postId: String, val account: String,
    /** 分からないことがある（くるっぷの一覧） */
    val url: String?,
    val media: List<MediaRef>,
)

@Serializable
enum class FailReason {
    @SerialName("no_post") NoPost,
    @SerialName("unsupported_page") UnsupportedPage,
    @SerialName("data_missing") DataMissing,
    @SerialName("adapter_missing") AdapterMissing,
}

sealed interface Resolved {
    /** name：投稿者の表示名。text：投稿の本文。thumb：画面に出ている 1 枚目の画像か、動画の表紙の URL。どちらも、取れなければ null */
    data class Found(val post: PostRef, val hit: Int?, val text: String? = null, val thumb: String? = null, val name: String? = null) : Resolved
    data class NotFound(val reason: FailReason) : Resolved
}

/** ホーム上部のタブで出しているリスト。`url` はリスト専用のページで、まだ分からなければ null */
data class HomeList(val url: String?)

class BridgeException(val code: String) : Exception(code)

object Adapter {
    private val json = Json

    /** 画像として保存してよい拡張子。`adapter_bridge.rs` と同じ */
    private val IMAGE_EXTS = setOf("jpg", "jpeg", "png", "gif", "webp", "avif")

    /** 大きすぎる文字をクリップボードに渡すと、アプリが落ちる */
    private const val MAX_TEXT = 100_000
    private const val MAX_HANDLE = 253

    @Serializable private data class RawOk(val ok: Boolean, val post: PostRef, val hit: Int?)
    @Serializable private data class RawFail(val ok: Boolean, val reason: FailReason)

    private const val HAVE = "const a = window.__snacchi; const ok = a && a.protocol === 1;"

    /** 座標は CSS ピクセル。アダプタがなくても必ず JSON が返る */
    fun pressScript(x: Float, y: Float) = "(() => { $HAVE let text = null, thumb = null; try { if (ok) { text = a.textAt($x, $y); thumb = a.thumbAt($x, $y); } } catch (e) {} " +
        "let name = null; try { if (ok) name = a.nameAt($x, $y); } catch (e) {} " +
        "return JSON.stringify({ resolved: ok ? a.resolveAt($x, $y) : { ok: false, reason: 'adapter_missing' }, text, thumb, name }); })()"

    /** その場所の横の動きを、サイトが使わないか。分からなければサイトに任せる */
    fun swipeFreeScript(x: Float, y: Float) = "(() => { $HAVE try { return ok && a.swipeFree($x, $y) === true; } catch (e) { return false; } })()"

    const val HAS_DRAFT = "(() => { $HAVE try { return ok && a.hasDraft() === true; } catch (e) { return false; } })()"
    const val NEW_ITEMS = "(() => { $HAVE try { return ok ? a.newItems() : null; } catch (e) { return null; } })()"
    const val REFRESH = "(() => { $HAVE try { return ok ? a.refresh() : 'reload'; } catch (e) { return 'reload'; } })()"
    /** いいねした投稿を受け取る。呼んでいる間だけ、アダプタがいいねを見張る */
    const val TAKE_LIKED = "(() => { $HAVE try { return ok && a.takeLiked ? a.takeLiked() : []; } catch (e) { return []; } })()"
    private const val MAX_LIKED = 20

    const val DRAWN = "(() => { $HAVE try { return ok ? a.drawn() : null; } catch (e) { return null; } })()"

    /** X のホームのタブで出しているリスト */
    const val HOME_LIST = "(() => { $HAVE try { return ok && a.homeList ? a.homeList() : null; } catch (e) { return null; } })()"

    /** ページが指定しているアイコンの URL */
    const val ICONS = "(() => { $HAVE try { return ok ? a.icons() : []; } catch (e) { return []; } })()"
    private const val MAX_ICONS = 5
    private const val MAX_ICON_URL = 200_000

    /** `https:`（ユーザー名の付いていないもの）と `data:image/` だけを受け取る */
    fun parseIcons(raw: String?): List<String> {
        val list = runCatching { json.parseToJsonElement(raw ?: "[]") as? JsonArray }.getOrNull() ?: return emptyList()
        return list.asSequence()
            .mapNotNull { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content }
            .filter { it.length <= MAX_ICON_URL && (it.startsWith("data:image/") || isPlainHttps(it)) }
            .take(MAX_ICONS)
            .toList()
    }

    private fun isPlainHttps(s: String): Boolean =
        s.startsWith("https://") && runCatching { URL(s).let { it.userInfo == null && it.host.isNotEmpty() } }.getOrDefault(false)

    /** 決まりは `adapter_bridge.rs` と同じ */
    fun parseHomeList(raw: String?): HomeList? {
        val o = runCatching { json.parseToJsonElement(raw ?: "null") as? JsonObject }.getOrNull() ?: return null
        val id = (o["id"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf(Regex("[0-9]{1,20}")::matches)
        return HomeList(id?.let { "https://x.com/i/lists/$it" })
    }

    /** 検査に通らない投稿は捨てる。決まりは `adapter_bridge.rs` と同じ */
    fun parseLiked(expected: SiteId, raw: String?): List<PostRef> {
        val posts = runCatching { json.parseToJsonElement(raw ?: "[]") as? JsonArray }.getOrNull() ?: return emptyList()
        return posts.take(MAX_LIKED).mapNotNull { p ->
            runCatching { json.decodeFromJsonElement(PostRef.serializer(), p).also { check(expected, it) } }.getOrNull()
        }
    }

    fun parseDrawn(raw: String?): Drawn? = runCatching { json.decodeFromString<Drawn?>(raw ?: "null") }.getOrNull()

    fun parsePress(expected: SiteId, raw: String): Resolved {
        val o = runCatching { json.parseToJsonElement(raw) as JsonObject }.getOrElse { throw BridgeException("malformed") }
        val resolved = parseResolve(expected, o["resolved"].toString())
        fun string(key: String) = (o[key] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull
        val text = string("text")?.takeIf { it.isNotBlank() && it.length <= MAX_TEXT }
        val thumb = string("thumb")?.takeIf { runCatching { checkUrl(it, expected.mediaHosts) }.isSuccess }
        val name = string("name")?.takeIf { it.length <= MAX_TEXT }
        return if (resolved is Resolved.Found) resolved.copy(text = text, thumb = thumb, name = name) else resolved
    }

    fun parseResolve(expected: SiteId, text: String): Resolved {
        try {
            val o = json.parseToJsonElement(text) as? JsonObject ?: throw BridgeException("malformed")
            val ok = o["ok"]?.jsonPrimitive?.booleanOrNull ?: throw BridgeException("malformed")
            if (!ok) return Resolved.NotFound(json.decodeFromJsonElement(RawFail.serializer(), o).reason)
            val raw = json.decodeFromJsonElement(RawOk.serializer(), o)
            check(expected, raw.post)
            if (raw.hit != null && raw.hit !in raw.post.media.indices) throw BridgeException("hit_out_of_range")
            return Resolved.Found(raw.post, raw.hit)
        } catch (_: SerializationException) {
            throw BridgeException("malformed")
        } catch (_: IllegalArgumentException) {
            throw BridgeException("malformed")
        }
    }

    private fun check(expected: SiteId, p: PostRef) {
        if (p.site != expected) throw BridgeException("site_mismatch")
        checkId(p.postId)
        // Bluesky のアカウント名はドメインの形（alice.bsky.social）で、Threads も . を使える
        if (p.site in setOf(SiteId.Bluesky, SiteId.Threads) && p.account.length <= MAX_HANDLE) p.account.split('.').forEach(::checkId) else checkId(p.account)
        p.url?.let { checkUrl(it, listOf(expected.postHost)) }
        p.media.forEachIndexed { i, m ->
            if (m.index != i) throw BridgeException("bad_media_index")
            m.mediaId?.let(::checkId)
            checkUrl(m.url, expected.mediaHosts)
            m.fallbackUrl?.let { checkUrl(it, expected.mediaHosts) }
            val ext = if (m.kind == MediaKind.Video) m.ext == "mp4" else m.ext in IMAGE_EXTS
            if (!ext) throw BridgeException("bad_ext")
        }
    }

    /** ファイル名に使うので、使える文字を絞る */
    private fun checkId(s: String) {
        if (!s.matches(Regex("[A-Za-z0-9_-]{1,128}"))) throw BridgeException("bad_id")
    }

    private fun checkUrl(s: String, hosts: List<String>) {
        val u = try {
            URI(s)
        } catch (_: URISyntaxException) {
            throw BridgeException("bad_url")
        }
        if (u.scheme != "https" || u.rawUserInfo != null || u.port != -1 || u.host == null) throw BridgeException("bad_url")
        if (hosts.none { if (it.startsWith("*.")) u.host.endsWith(it.drop(1)) else u.host == it }) throw BridgeException("host_not_allowed")
    }
}
