package app.snacchi.site

import app.snacchi.workspace.SiteId

/** ログインのページと、ログインの途中で開くことがある規約などのページ。どちらも、サイトのホストの中のもの */
private class LoginPages(val login: Regex, val aside: Regex)

private fun pages(login: String, aside: String) = LoginPages(Regex("https://$login([/?#].*)?"), Regex("https://$aside([/?#].*)?"))

/** URL で見分けられないサイトは null。Bluesky と Misskey は URL を変えずにログインの画面を出し、`Web` はどんなサイトか分からない */
private fun loginPages(site: SiteId): LoginPages? = when (site) {
    SiteId.X -> pages(
        "(www\\.)?(x|twitter)\\.com/(login|i/flow/(login|signup|password_reset)|i/jf/onboarding|account/(access|begin_password_reset))",
        "((help|support|legal)\\.x\\.com|x\\.com/([a-z-]+/)?(tos|privacy))",
    )
    SiteId.Pommu -> pages("(login\\.dlsite\\.com|www\\.dlsite\\.com/[a-z-]+/login)", "(www\\.dlsite\\.com|ch\\.dlsite\\.com/static)")
    SiteId.Chiact -> pages("chiact\\.net/(login|signup|link/callback)", "((contact|lp)\\.chiact\\.net|chiact\\.net/terms)")
    SiteId.Mixi2 -> pages("mixi\\.social/(signin|signup)", "mixi\\.social/(terms|privacy)")
    // 画面を確かめられないので、よくある形で見分ける。違っていれば、何もしないのと同じ
    SiteId.Crepu -> pages("crepu\\.net/(login|signin|sign_in|signup|sign_up)", "crepu\\.net/(terms|privacy)")
    // 規約などのページは、サイトのホストの外にある
    SiteId.Threads -> pages("www\\.threads\\.com/login", "www\\.threads\\.com/terms")
    SiteId.Bluesky, SiteId.MisskeyIo, SiteId.Web -> null
}

/** ログインや登録の画面か。URL で見分けられないサイトでは false */
fun isLoginPage(link: PostLink): Boolean = loginPages(link.site)?.login?.matches(link.url) ?: false

/**
 * ログインを終えて、サイトの画面に移ったところか。`visited` は、いまのページまでの履歴の URL。
 * 規約などのページは、ログインの途中かもしれないので、終えたことにしない
 */
fun leftLogin(site: SiteId, visited: List<String>): Boolean {
    val pages = loginPages(site) ?: return false
    // サイトの外にいるのは、ログインの途中だけ（`classify`）
    fun isLogin(url: String) = outsideHost(site, url) != null || pages.login.matches(url)
    val now = visited.lastOrNull() ?: return false
    return !isLogin(now) && !pages.aside.matches(now) && visited.any(::isLogin)
}
