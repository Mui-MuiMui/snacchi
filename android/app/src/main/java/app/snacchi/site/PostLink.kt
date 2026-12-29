package app.snacchi.site

import app.snacchi.workspace.SiteId
import java.net.URI
import java.net.URISyntaxException

/** コピーや共有で渡された文から読み取った、対象サイトの URL */
data class PostLink(val site: SiteId, val url: String) {
    companion object {
        private val TRACKING = setOf("fbclid", "gclid", "ref_src", "ref_url")
        /** サイトの共有で付くもの */
        private val SHARE_TRACKING = mapOf(SiteId.X to setOf("s", "t"), SiteId.Threads to setOf("xmt", "slof", "igshid", "hwta"))
        private val STOP = Regex("[\\s<>\"「」『』（）【】、。]+")
        private const val TRAILING = ".,!?)]}';:"

        /**
         * `text` の中で最初の、対象サイトの URL。追跡用のパラメータを落とし、https にそろえる。
         * 決まりは Windows 版（`post_link.rs`）と同じで、`adapters/fixtures/post-links.json` で突き合わせる
         */
        fun find(text: String): PostLink? = text.split(STOP).firstNotNullOfOrNull { word ->
            val at = listOf(word.indexOf("https://"), word.indexOf("http://")).filter { it >= 0 }.minOrNull()
            at?.let { normalize(word.substring(it).trimEnd(*TRAILING.toCharArray())) }
        }

        /** ほかのアプリで押されたリンク。ログインの画面は、始めたブラウザで続けないと終わらないので null */
        fun pressed(url: String): PostLink? = normalize(url)?.takeUnless(::isLoginPage)

        internal fun normalize(raw: String): PostLink? {
            val url = try {
                URI(raw)
            } catch (_: URISyntaxException) {
                return null
            }
            if (url.rawUserInfo != null || url.port != -1) return null
            val path = url.rawPath.orEmpty().ifEmpty { "/" }
            val (site, base) = when (url.host?.lowercase()) {
                "x.com", "www.x.com", "mobile.x.com", "twitter.com", "www.twitter.com", "mobile.twitter.com" -> SiteId.X to "https://x.com"
                "bsky.app", "www.bsky.app" -> SiteId.Bluesky to "https://bsky.app"
                "chiact.net", "www.chiact.net" -> SiteId.Chiact to "https://chiact.net"
                "mixi.social", "www.mixi.social" -> SiteId.Mixi2 to "https://mixi.social"
                "crepu.net", "www.crepu.net" -> SiteId.Crepu to "https://crepu.net"
                "misskey.io", "www.misskey.io" -> SiteId.MisskeyIo to "https://misskey.io"
                "threads.com", "www.threads.com", "threads.net", "www.threads.net" -> SiteId.Threads to "https://www.threads.com"
                "ch.dlsite.com" -> if (path == "/pommu" || path.startsWith("/pommu/")) SiteId.Pommu to "https://ch.dlsite.com" else return null
                else -> return null
            }
            val query = url.rawQuery.orEmpty().split('&').filter {
                val key = it.substringBefore('=')
                it.isNotEmpty() && !key.startsWith("utm_") && key !in TRACKING && key !in SHARE_TRACKING[site].orEmpty()
            }
            return PostLink(site, base + path + if (query.isEmpty()) "" else "?" + query.joinToString("&"))
        }
    }
}
