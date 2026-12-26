package app.snacchi

import app.snacchi.site.PostLink
import app.snacchi.workspace.SiteId
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.w3c.dom.Element

/** ほかのアプリで押されたリンク */
class PressedLinkTest {
    @Test fun postsAndProfilesOpenInTheColumnOfTheirSite() {
        assertEquals(PostLink(SiteId.X, "https://x.com/sample/status/100"), PostLink.pressed("http://twitter.com/sample/status/100?s=20"))
        assertEquals(PostLink(SiteId.X, "https://x.com/sample"), PostLink.pressed("https://x.com/sample"))
        assertEquals(PostLink(SiteId.Crepu, "https://crepu.net/post/100"), PostLink.pressed("https://www.crepu.net/post/100"))
    }

    @Test fun loginPagesStayInTheBrowser() {
        for (url in listOf("https://x.com/login", "https://twitter.com/i/flow/login", "https://chiact.net/login/google/callback?code=a&state=b", "https://mixi.social/signin")) {
            assertNull(url, PostLink.pressed(url))
        }
    }

    /** AndroidManifest で受け取るドメインは、どれも対応サイトのもの。1 つでも読めないと、押したリンクがブラウザに戻る */
    @Test fun everyHostInTheManifestBelongsToASite() {
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/AndroidManifest.xml"))
        val filters = doc.getElementsByTagName("intent-filter").let { l -> (0 until l.length).map { l.item(it) as Element } }
        val sites = filters.flatMap { filter ->
            val data = filter.getElementsByTagName("data").let { l -> (0 until l.length).map { l.item(it) as Element } }
            val prefix = data.map { it.getAttribute("android:pathPrefix") }.firstOrNull { it.isNotEmpty() }
            data.map { it.getAttribute("android:host") }.filter { it.isNotEmpty() }.map { host -> host to PostLink.pressed("https://$host${prefix}1")?.site }
        }
        assertEquals(emptyList<String>(), sites.filter { it.second == null }.map { it.first })
        assertEquals(SiteId.entries.toSet() - SiteId.Web, sites.map { it.second }.toSet())
    }
}
