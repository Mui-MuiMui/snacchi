package app.snacchi

import app.snacchi.site.leftLogin
import app.snacchi.workspace.SiteId
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LoginHistoryTest {
    /** サイトごとの、ログインの流れ。最後だけが、ログインを終えたあとのページ */
    private val flows = mapOf(
        SiteId.X to listOf("https://x.com/", "https://x.com/i/jf/onboarding/web?mode=login&redirect_after_login=%2F", "https://x.com/en/tos", "https://x.com/i/flow/login", "https://x.com/home"),
        SiteId.Pommu to listOf(
            "https://ch.dlsite.com/pommu/", "https://www.dlsite.com/home/login/=/_query/https%3A%2F%2Fch.dlsite.com%2Fpommu%2F", "https://login.dlsite.com/login?user=self",
            "https://login.dlsite.com/password/forgot", "https://access.line.me/oauth2/v2.1/login", "https://www.dlsite.com/home/", "https://ch.dlsite.com/pommu/",
        ),
        SiteId.Chiact to listOf(
            "https://chiact.net/home", "https://chiact.net/login", "https://chiact.net/terms", "https://accounts.google.com/v3/signin", "https://chiact.net/login/google/callback?code=a&state=b", "https://chiact.net/home",
        ),
        SiteId.Mixi2 to listOf("https://mixi.social/", "https://mixi.social/signin", "https://mixi.social/terms", "https://account.mixi.com/login", "https://mixi.social/home"),
        SiteId.Crepu to listOf("https://crepu.net/", "https://crepu.net/login", "https://crepu.net/"),
    )

    @Test fun onlyTheSitePageAfterTheLoginEndsIt() {
        for ((site, flow) in flows) for (n in 1..flow.size) {
            val visited = flow.take(n)
            if (n == flow.size) assertTrue("$site $visited", leftLogin(site, visited)) else assertFalse("$site $visited", leftLogin(site, visited))
        }
    }

    @Test fun ordinaryPagesKeepTheirHistory() {
        val visits = mapOf(
            SiteId.X to listOf("https://x.com/home", "https://x.com/signin/status/1", "https://x.com/loginbonus", "https://x.com/i/lists/1", "https://x.com/i/flow/add_email", "https://x.com/search?q=/login"),
            SiteId.Bluesky to listOf("https://bsky.app/", "https://bsky.app/profile/login", "https://bsky.app/"),
            SiteId.Pommu to listOf("https://ch.dlsite.com/pommu/", "https://www.dlsite.com/home/work/=/product_id/RJ1.html", "https://ch.dlsite.com/pommu/posts/1"),
            SiteId.Chiact to listOf("https://chiact.net/home", "https://chiact.net/posts/1", "https://chiact.net/settings/account/login-history", "https://chiact.net/home"),
            SiteId.Mixi2 to listOf("https://mixi.social/home", "https://mixi.social/@signin/posts/1", "https://mixi.social/home"),
            SiteId.Crepu to listOf("https://crepu.net/", "https://crepu.net/post/1", "https://crepu.net/"),
            SiteId.Web to listOf("https://example.com/", "https://example.com/login", "https://example.com/"),
        )
        for ((site, visited) in visits) for (n in 0..visited.size) assertFalse("$site ${visited.take(n)}", leftLogin(site, visited.take(n)))
    }
}
