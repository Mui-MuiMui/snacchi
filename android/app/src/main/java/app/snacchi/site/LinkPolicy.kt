package app.snacchi.site

import app.snacchi.workspace.SiteId

enum class LinkTarget { InColumn, External, Block }

/** リンクの行き先の振り分け（要件 F2-4）。決まりは `desktop/src-tauri/src/site_host/policy.rs` と同じ。`newWindow`：新しいウィンドウで開くリンクか */
fun classify(site: SiteId, current: String?, uri: String, newWindow: Boolean = false): LinkTarget {
    if (uri == "about:blank") return LinkTarget.InColumn
    val url = httpUrl(uri) ?: return LinkTarget.Block
    val host = url.host
    if (site == SiteId.Web) return if (!newWindow || sameHost(current, host)) LinkTarget.InColumn else LinkTarget.External
    val entrance = site.loginEntrances.any { matches(host, it.host) && url.path.startsWith(it.pathPrefix) }
    // サイトの外にいるのは、ログインの入口から出たときだけ。戻るまではカラムの中で移動させる
    val inLogin = current?.let(::httpUrl)?.let { !inSite(site, it.host) } ?: false
    return if (inSite(site, host) || entrance || inLogin) LinkTarget.InColumn else LinkTarget.External
}

/** 今いる URL と同じホストか、どちらかがもう一方のサブドメインか（`www.` の有無は問わない） */
private fun sameHost(current: String?, host: String): Boolean {
    val now = current?.let(::httpUrl)?.host?.lowercase()?.removePrefix("www.") ?: return false
    val to = host.lowercase().removePrefix("www.")
    return matches(now, to) || matches(to, now)
}

internal class HttpUrl(val host: String, val path: String)

// java.net.URI は、| や下線のあるホストを受け付けない。どちらも実際のリンクにあるので、要る所だけを自分で読む
private val HTTP_URL = Regex("https?://(?:[^/\\\\?#]*@)?(\\[[^]]+]|[^/\\\\?#:@]+)(?::\\d*)?([/\\\\][^?#]*)?(?:[?#].*)?", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL))

internal fun httpUrl(s: String): HttpUrl? = HTTP_URL.matchEntire(s)?.destructured?.let { (host, path) -> HttpUrl(host, path) }

private fun inSite(site: SiteId, host: String) = site.navigationHosts.any { matches(host, it) } && site.outsideHosts.none { matches(host, it) }

private fun matches(host: String, base: String) = host.lowercase().let { it == base || it.endsWith(".$base") }

/** サイトの外（ログインの途中や、転送された先）にいるときの、いまのホスト。サイトの中なら null。URL を指定したカラムでは、いつも返す */
fun outsideHost(site: SiteId, url: String): String? =
    httpUrl(url)?.host?.takeIf { !inSite(site, it) }

private val POST_PAGE = Regex("https://(x\\.com/[^/]+/status/|bsky\\.app/profile/[^/]+/post/|mixi\\.social/@[^/]+/posts/|crepu\\.net/post/|misskey\\.io/notes/|www\\.threads\\.com/@[^/]+/post/|ch\\.dlsite\\.com/pommu/posts/|chiact\\.net/(posts/|[^#]*[?&]post=)).+")

/** 1 つの投稿や画像を開いているページか。一覧なら false */
fun isPostPage(url: String): Boolean = POST_PAGE.matches(url)
