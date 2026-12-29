package app.snacchi

import app.snacchi.media.redirectTarget
import app.snacchi.media.PostAction
import app.snacchi.media.actionsFor
import app.snacchi.site.*
import app.snacchi.site.Scheduler.Action
import app.snacchi.workspace.*
import java.io.File
import java.net.URL
import org.junit.Assert.*
import org.junit.Test

class CoreTest {
    private fun ws() = Workspace().apply(Command.CreateProfile(SiteId.X, " 本アカ ")).apply(Command.AddColumn(SiteId.X, "p1"))
    private fun rejected(block: () -> Unit) = assertThrows(WorkspaceException::class.java, block)

    @Test fun columnsAndProfiles() {
        var w = ws().apply(Command.AddColumn(SiteId.X, "p1"))
        assertEquals(listOf("c1", "c2"), w.columns.map { it.id })
        assertEquals("本アカ", w.profiles.single().name)
        w = w.apply(Command.MoveColumn("c1", 1))
        assertEquals(listOf("c2", "c1"), w.columns.map { it.id })
        rejected { w.apply(Command.MoveColumn("c1", 2)) }
        rejected { w.apply(Command.AddColumn(SiteId.Pommu, "p1")) }
        rejected { w.apply(Command.CreateProfile(SiteId.X, "本アカ")) }
        w = w.apply(Command.DeleteProfile("p1"))
        assertTrue(w.columns.isEmpty())
        // 消した番号は使い回さない。前の人のログインが残っていても混ざらない
        assertEquals("p2", w.apply(Command.CreateProfile(SiteId.X, "a")).profiles.single().id)
    }

    @Test fun aListShownOnHomeBecomesItsOwnPage() {
        assertEquals(HomeList("https://x.com/i/lists/1234567890"), Adapter.parseHomeList("""{"id":"1234567890"}"""))
        for (id in listOf("null", "12", "\"\"", "\"12/../34\"", "\"123456789012345678901\"")) assertEquals(HomeList(null), Adapter.parseHomeList("""{"id":$id}"""))
        for (raw in listOf(null, "null", "", "3")) assertEquals(null, Adapter.parseHomeList(raw))
    }

    @Test fun aColumnGoesBackToItsStartPageUntilItIsCleared() {
        val list = "https://x.com/i/lists/1"
        fun Workspace.elsewhere() = copy(columns = columns.map { it.copy(url = "https://x.com/a/status/1") })
        val chosen = ws().apply(Command.SetStartPage("c1", list))
        assertEquals("https://x.com/home", chosen.columns.single().url) // 選んだだけでは移動しない
        val copied = chosen.elsewhere().apply(Command.AddSet("b", copyCurrent = true)).atStartPages()
        assertEquals(listOf(list, list), copied.columns.map { it.url }) // セットにコピーしても持っていく
        assertEquals(list, copied.columns[0].homeUrl)
        rejected { chosen.apply(Command.SetStartPage("c1", "https://bsky.app/")) }
        val cleared = chosen.apply(Command.SetStartPage("c1", null)).elsewhere().atStartPages().columns.single()
        assertEquals("https://x.com/a/status/1", cleared.url)
        assertEquals("https://x.com/home", cleared.homeUrl)
    }

    @Test fun badSettingsAreRejected() {
        rejected { ws().apply(Command.UpdateSettings(Settings(filenameTemplate = "{nope}"))) }
        rejected { ws().apply(Command.UpdateSettings(Settings(suspendAfterSecs = 60, discardAfterSecs = 30))) }
        rejected { ws().apply(Command.SetAutoRefresh("c1", 0)) }
    }

    @Test fun storeSurvivesARoundTrip() {
        val f = File.createTempFile("workspace", ".json").apply { delete() }
        val store = Store(f)
        assertEquals(Workspace(), store.load())
        store.save(ws())
        assertEquals(ws(), store.load())
        f.writeText("{broken")
        assertTrue(runCatching { store.load() }.isFailure)
        f.writeText("""{"profiles":[{"id":"p1"},{"id":"p7","name":"p""")
        // 番号を使い直すと、残っているログイン情報が別のプロファイルのものになる
        store.setAside()
        assertEquals(7, store.load().profileSeq)
        f.writeText("""{"profile_seq": 7, "x": "p2147483647", """)
        store.setAside()
        assertTrue(File(f.path + ".broken1").delete())
        assertEquals("p8", store.load().apply(Command.CreateProfile(SiteId.X, "a")).profiles.single().id)
        assertTrue(store.hasSetAside)
        f.delete()
        File(f.path + ".broken").delete()
    }

    @Test fun links() {
        fun x(uri: String, current: String? = "https://x.com/home") = classify(SiteId.X, current, uri)
        assertEquals(LinkTarget.InColumn, x("https://x.com/a/status/1?s=20"))
        assertEquals(LinkTarget.InColumn, x("https://mobile.twitter.com/a"))
        assertEquals(LinkTarget.External, x("https://evilx.com/"))
        assertEquals(LinkTarget.External, x("https://example.com/a b|c?q=[1]".replace(" ", "%20").replace("|", "%7C")))
        assertEquals(LinkTarget.Block, x("javascript:alert(1)"))
        assertEquals(LinkTarget.Block, x("intent://x#Intent;end"))
        fun chiact(uri: String, current: String) = classify(SiteId.Chiact, current, uri)
        val home = "https://chiact.net/home"
        assertEquals(LinkTarget.InColumn, chiact("https://accounts.clip-studio.com/login", home))
        assertEquals(LinkTarget.InColumn, chiact("https://x.com/i/oauth2/authorize?x=1", home))
        assertEquals(LinkTarget.External, chiact("https://x.com/someone", home))
        // Bluesky の投稿の中のリンクは、サブドメインの転送を通って外へ出る
        fun bluesky(uri: String) = classify(SiteId.Bluesky, "https://bsky.app/", uri, true)
        assertEquals(LinkTarget.InColumn, bluesky("https://bsky.app/profile/a"))
        assertEquals(LinkTarget.External, bluesky("https://go.bsky.app/redirect?u=https%3A%2F%2Fexample.com%2F"))
        // Threads は、Instagram のログインの画面だけをカラムの中で開く
        fun threads(uri: String) = classify(SiteId.Threads, "https://www.threads.com/", uri)
        for (u in listOf("https://www.instagram.com/threads/sso/?waterfall_id=a", "https://www.instagram.com/accounts/login/?next=a")) assertEquals(u, LinkTarget.InColumn, threads(u))
        for (u in listOf("https://www.instagram.com/sample/", "https://www.instagram.com/threads/", "https://l.threads.com/?u=a")) assertEquals(u, LinkTarget.External, threads(u))
        // ログインの途中は、どこへでもカラムの中で移る
        assertEquals(LinkTarget.InColumn, chiact("https://id.example.com/", "https://accounts.clip-studio.com/login"))
    }

    @Test fun mediaRedirects() {
        fun to(location: String?) = redirectTarget(URL("https://bsky.social/xrpc/a"), location, SiteId.Bluesky.mediaRedirectHosts)?.toString()
        for (u in listOf("https://a.us-east.host.bsky.network/x", "https://a.b.r2.cloudflarestorage.com/x?s=1")) assertEquals(u, to(u))
        for (u in listOf(null, "http://a.host.bsky.network/x", "https://evilhost.bsky.network/x", "https://host.bsky.network.evil.example/x", "/x", "file:///x")) assertNull(u, to(u))
        assertNull(redirectTarget(URL("https://pbs.twimg.com/a"), "https://a.host.bsky.network/x", SiteId.X.mediaRedirectHosts))
    }

    @Test fun webColumnLinks() {
        fun web(uri: String, newWindow: Boolean, current: String? = "https://www.example.com/home") = classify(SiteId.Web, current, uri, newWindow)
        for (u in listOf("https://example.com/a", "https://id.example.com/login")) {
            assertEquals(u, LinkTarget.InColumn, web(u, false))
            assertEquals(u, LinkTarget.InColumn, web(u, true))
        }
        for (u in listOf("https://other.example/", "https://notexample.com/")) {
            assertEquals(u, LinkTarget.InColumn, web(u, false))
            assertEquals(u, LinkTarget.External, web(u, true))
        }
        for (u in listOf("https://my_site.example.com/", "https://example.com/a|b", "https://example.com/files/[2024]")) assertEquals(u, LinkTarget.InColumn, web(u, false))
        assertEquals(LinkTarget.External, web("https://example.com@other.example/", true))
        assertEquals(LinkTarget.External, web("https://example.com/", true, current = null))
        assertEquals(LinkTarget.Block, web("intent://a#Intent;end", false))
    }

    @Test fun webColumnKeepsItsAddress() {
        val w = Workspace().apply(Command.CreateProfile(SiteId.Web, "a")).apply(Command.CreateProfile(SiteId.X, "a"))
        val c = w.apply(Command.AddWebColumn("example.org", "p1")).checked().columns.single()
        assertEquals("https://example.org/", c.homeUrl)
        assertEquals("https://example.org/", c.url)
        rejected { w.apply(Command.AddWebColumn("https://example.org/", "p2")) }
        rejected { w.apply(Command.AddWebColumn("https://x.com/home", "p1")) }
        rejected { w.apply(Command.AddWebColumn("javascript:alert(1)", "p1")) }
        rejected { w.apply(Command.AddColumn(SiteId.Web, "p1")) }
        rejected { w.copy(columns = listOf(c.copy(home = null))).checked() }
        assertEquals("a 2", w.freeName(SiteId.Web, "A").lowercase())
        assertEquals("b", w.freeName(SiteId.Web, "b"))
        w.apply(Command.CreateProfile(SiteId.Web, w.freeName(SiteId.Web, "a".repeat(63) + ".example.com")))
    }

    @Test fun postPages() {
        val posts = listOf(
            "https://x.com/a/status/1", "https://x.com/a/status/1/photo/2",
            "https://ch.dlsite.com/pommu/posts/12", "https://ch.dlsite.com/pommu/posts/12/images/1",
            "https://chiact.net/posts/0d56fa02", "https://chiact.net/home?post=0d56fa02", "https://chiact.net/home?tab=a&post=0d56fa02",
        )
        for (u in listOf("https://bsky.app/profile/a.bsky.social/post/3n5j4wsbv622a", "https://misskey.io/notes/a1", "https://www.threads.com/@a.b/post/a1")) assertTrue(u, isPostPage(u))
        val feeds = listOf("https://bsky.app/", "https://bsky.app/profile/a.bsky.social", "https://x.com/home", "https://x.com/a", "https://ch.dlsite.com/pommu/?tab=follow", "https://chiact.net/home", "https://chiact.net/home?repost=1", "https://misskey.io/@a", "https://www.threads.com/@a.b")
        assertEquals(posts, (posts + feeds).filter(::isPostPage))
    }

    /** Pommu と Chiact は、自動更新がオフなら新着が分からないので、通知のための常駐もしない */
    @Test fun notifiesOnlyWhenNewItemsCanBeCounted() {
        fun notifies(site: SiteId, refresh: Int?, on: Boolean) = Column("c1", site, "p1", site.home.orEmpty(), autoRefreshSecs = refresh, notify = on).notifies
        assertTrue(notifies(SiteId.X, null, true))
        assertTrue(notifies(SiteId.Pommu, 60, true))
        assertTrue(notifies(SiteId.Bluesky, null, true))
        assertFalse(notifies(SiteId.Pommu, null, true))
        assertFalse(notifies(SiteId.Pommu, 60, false))
        assertFalse(notifies(SiteId.Web, 60, true))
        assertFalse(notifies(SiteId.Mixi2, 60, true))
        assertTrue(notifies(SiteId.Crepu, null, true))
    }

    @Test fun refreshAndCheck() {
        val s = Scheduler()
        fun due(sec: Int, refresh: Int? = 60, ready: Boolean = true) = s.due(refresh, false, ready, sec * 1000L)
        assertNull(due(0))
        assertEquals(Action.CheckNewItems, due(30))
        assertEquals(Action.Refresh, due(60))
        s.refreshed()
        assertEquals(Action.CheckNewItems, due(65))
        assertEquals(Action.CheckNewItems, due(70)) // 数えられるまで聞き直す
        s.observe(2, false)
        assertNull(due(75))
        assertNull(due(600, ready = false))
        assertEquals(Action.Refresh, due(601))
        s.postpone()
        assertEquals(Action.CheckNewItems, due(625))
        assertEquals(Action.Refresh, due(626))
        assertNull(due(700, refresh = null))
        assertNull(due(701)) // オフにしたら基準から取り直す
    }

    @Test fun columnsWithTheSameIntervalTakeTurns() {
        val all = List(5) { Scheduler(phase = Scheduler.nextPhase()) }
        fun refreshes(from: Int, to: Int, catchUpMs: Int = 60_000) = (from..to step 5).flatMap { k ->
            all.indices.filter { all[it].due(60, false, true, k * 1000L, catchUpMs) == Action.Refresh }.map { it to k }
        }
        val found = refreshes(0, 600)
        assertEquals("$found", found.size, found.distinctBy { it.second }.size) // どの回も重ならない
        for (i in all.indices) {
            val mine = found.filter { it.first == i }.map { it.second }
            assertTrue("$mine", mine[0] in 60..120)
            assertTrue("$mine", mine.zipWithNext().all { (a, b) -> b - a == 60 }) // 間隔は選んだとおり
        }
        // ほかのセットを出していて、全部の番が過ぎてから戻った
        val back = refreshes(6000, 6060).distinctBy { it.first }
        assertEquals("$back", 5, back.distinctBy { it.second }.size)
        // 眠っている端末は 40 秒だけ起きる。どのカラムも、その前半に更新する
        val woken = refreshes(9000, 9040, Scheduler.CATCH_UP_ASLEEP_MS)
        assertEquals("$woken", all.indices.toSet(), woken.map { it.first }.toSet())
        assertTrue("$woken", woken.all { it.second <= 9020 })
    }

    @Test fun manyFrequentRefreshesOfOneSiteAreWarnedAbout() {
        fun x(id: String, secs: Int?, site: SiteId = SiteId.X, set: String = "s1", notify: Boolean = false) = Column(id, site, "p1", "", autoRefreshSecs = secs, set = set, notify = notify)
        fun warned(vararg c: Column) = c.first().refreshesOften(c.toList())
        assertTrue(warned(x("c1", 60)))
        assertFalse(warned(x("c1", 300), x("c2", 300)))
        assertTrue(warned(x("c1", 900), x("c2", 300), x("c3", 300)))
        assertFalse(warned(x("c1", null), x("c2", 60), x("c3", 60), x("c4", 60)))
        assertTrue(warned(x("c1", 60, SiteId.Bluesky)))
        assertTrue(warned(x("c1", 300, SiteId.Pommu), x("c2", 300, SiteId.Pommu), x("c3", 300, SiteId.Pommu)))
        assertFalse(warned(x("c1", 300), x("c2", 300), x("c3", 300, SiteId.Bluesky))) // 違うサイトは一緒に数えない
        fun web(id: String, home: String) = x(id, 300, SiteId.Web).copy(home = home)
        assertTrue(warned(web("c1", "https://a.example/"), web("c2", "https://www.a.example/x"), web("c3", "https://a.example/y")))
        assertFalse(warned(web("c1", "https://a.example/"), web("c2", "https://b.example/"), web("c3", "https://c.example/")))
        assertFalse(warned(x("c1", 300), x("c2", 300), x("c3", 300, set = "s2"))) // ほかのセットを出している間は止まる
        assertTrue(warned(x("c1", 300), x("c2", 300), x("c3", 300, set = "s2", notify = true)))
    }

    @Test fun aPostponedRefreshIsRetriedEvenWhenThePageCannotBeCounted() {
        val s = Scheduler()
        s.due(60, false, true, 0)
        s.refreshed() // 読み込み終えたが、newItems() は null のまま
        val actions = (12..16).map { k -> s.due(60, false, true, k * 5_000L).also { if (it == Action.Refresh) s.postpone() } }
        assertEquals(listOf(Action.Refresh, Action.CheckNewItems, Action.Refresh, Action.CheckNewItems, Action.Refresh), actions)
    }

    @Test fun unreadCountIsReadWithEverythingOffAndSoonAfterALoad() {
        val s = Scheduler(clears = true)
        s.refreshed()
        assertEquals(Action.CheckNewItems, s.due(null, false, true, 0))
        assertEquals(Action.CheckNewItems, s.due(null, false, true, 5_000)) // 数えられるまで聞き直す
        s.observe(2, false)
        assertNull(s.due(null, false, true, 9_000))
        assertEquals(Action.CheckNewItems, s.due(60, false, true, 600_000)) // オンにしても、すぐには更新しない
    }

    @Test fun notifiesOnlyWhenTheCountGoesUp() {
        val s = Scheduler()
        assertEquals(listOf(false, true, false, false, true), listOf(5, 7, 7, 0, 1).map { s.observe(it, true) })
        assertFalse(s.observe(9, false))
        // 読むと 0 に戻る未読の数は、最初からある分も知らせる。減って残った分は、読んだあとに増えた分
        val x = Scheduler(clears = true)
        assertEquals(listOf(true, false, true, true, false), listOf(2, 2, 3, 1, 0).map { x.observe(it, true) })
    }

    @Test fun outside_host_is_shown_only_off_the_site() {
        assertNull(outsideHost(SiteId.X, "https://mobile.x.com/home"))
        assertNull(outsideHost(SiteId.X, "about:blank"))
        assertNull(outsideHost(SiteId.X, ""))
        assertEquals("bsky.app", outsideHost(SiteId.Web, "https://bsky.app/"))
        assertEquals("accounts.google.com", outsideHost(SiteId.Chiact, "https://accounts.google.com/signin?x=1"))
        assertEquals("x.com.evil.example", outsideHost(SiteId.X, "https://x.com.evil.example/login"))
        assertEquals("x.com_login.evil.example", outsideHost(SiteId.X, "https://x.com_login.evil.example/"))
    }

    @Test fun actions() {
        fun media(vararg k: MediaKind) = k.mapIndexed { i, kind -> MediaRef(kind, i, "m$i", "https://pbs.twimg.com/$i", "jpg") }
        fun labels(hit: Int?, vararg k: MediaKind) = actionsFor(PostRef(SiteId.X, "1", "a", "https://x.com/a/status/1", media(*k)), hit, null).map { it.label }
        assertEquals(listOf("URL をコピー", "あとで見る"), labels(null))
        assertEquals(listOf("URL をコピー", "あとで見る", "この画像を保存"), labels(null, MediaKind.Image))
        assertEquals(listOf("URL をコピー", "あとで見る", "すべての画像を保存"), labels(null, MediaKind.Image, MediaKind.Image))
        assertEquals(listOf("URL をコピー", "あとで見る", "この画像を保存", "すべての画像を保存"), labels(1, MediaKind.Image, MediaKind.Image))
        assertEquals(listOf("URL をコピー", "あとで見る", "動画を保存"), labels(null, MediaKind.Video))
        val post = PostRef(SiteId.X, "1", "a", "https://x.com/a/status/1", emptyList())
        assertEquals(listOf("URL をコピー", "あとで見る", "本文をコピー", "本文を選択してコピー"), actionsFor(post, null, "本文").map { it.label })
        val mixi2 = PostRef(SiteId.Mixi2, "1", "a", "https://mixi.social/@a/posts/1", emptyList())
        assertTrue(actionsFor(mixi2, null, null).last() is PostAction.Unavailable)
        val two = mixi2.copy(media = List(2) { MediaRef(MediaKind.Image, it, "m$it", "https://media.mixi.social/$it", "webp") })
        assertEquals(listOf("URL をコピー", "あとで見る", "この画像を保存", "すべての画像を保存（mixi2 では使えません）"), actionsFor(two, 1, null).map { it.label })
        val crepu = PostRef(SiteId.Crepu, "unknown", "a", null, emptyList())
        assertEquals(listOf("本文をコピー", "本文を選択してコピー"), actionsFor(crepu, null, "本文").map { it.label })
        val movie = mixi2.copy(media = listOf(MediaRef(MediaKind.Video, 0, "m", "https://media.mixi.social/playlist.m3u8", "mp4")))
        assertTrue("動画を保存" in actionsFor(movie, 0, null).map { it.label })
    }

    @Test fun pressedText() {
        val found = """{"ok":true,"post":{"site":"x","postId":"1","account":"a","url":"https://x.com/a/status/1","media":[]},"hit":null}"""
        fun text(json: String) = (Adapter.parsePress(SiteId.X, """{"resolved":$found,"text":$json}""") as Resolved.Found).text
        assertEquals("一行目\n二行目", text("\"一行目\\n二行目\""))
        // 本文がおかしくても、URL のコピーなどは使えるようにする
        for (bad in listOf("null", "1", "{}", "\" \"", "\"${"a".repeat(100_001)}\"")) assertNull(text(bad))
        fun thumb(url: String) = (Adapter.parsePress(SiteId.X, """{"resolved":$found,"text":null,"thumb":"$url"}""") as Resolved.Found).thumb
        val small = "https://pbs.twimg.com/media/A?format=jpg&name=small"
        assertEquals(small, thumb(small))
        for (bad in listOf("", "https://example.com/a.jpg", "http://pbs.twimg.com/a.jpg")) assertNull(thumb(bad))
        assertTrue(Adapter.parsePress(SiteId.X, """{"resolved":{"ok":false,"reason":"no_post"},"text":null}""") is Resolved.NotFound)
        assertTrue(runCatching { Adapter.parsePress(SiteId.X, "[]") }.exceptionOrNull() is BridgeException)
    }
}
