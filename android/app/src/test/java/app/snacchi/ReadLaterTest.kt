package app.snacchi

import app.snacchi.site.Adapter
import app.snacchi.site.Resolved
import app.snacchi.workspace.LaterPost
import app.snacchi.workspace.ReadLater
import app.snacchi.workspace.SiteId
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class ReadLaterTest {
    private val fixtures = File("../../adapters/fixtures")
    private fun post(n: Int) = LaterPost(SiteId.X, "https://x.com/sample/status/$n", "sample", 0)
    private fun items(json: String) = Json.parseToJsonElement(json).jsonObject["posts"]!!.jsonArray.toList()

    @Test fun theNewestComesFirstAndTheSamePostIsKeptOnce() {
        val list = listOf(1, 2, 1).fold(ReadLater()) { l, n -> l.with(post(n)) }
        assertEquals(listOf(post(1), post(2)), ReadLater.parse(list.toJson()).posts)
        assertEquals(listOf(post(2)), list.without(post(1).url).posts)
    }

    @Test fun whatANewerVersionWroteIsKept() {
        val sample = fixtures.resolve("read-later.json").readText()
        val list = ReadLater.parse(sample)
        assertEquals(listOf("https://x.com/sample/status/100", "https://crepu.net/post/100"), list.posts.map { it.url })
        assertEquals(items(sample).drop(1), items(list.without("https://x.com/sample/status/100").toJson()))
    }

    @Test fun aBrokenFileIsNotReadAsEmpty() {
        for (text in listOf("{ not json", "[]", "{}")) assertThrows(IllegalArgumentException::class.java) { ReadLater.parse(text) }
    }

    @Test fun crepuKeepsOnlyTheUrl() {
        fun of(site: SiteId, name: String) = LaterPost.of((Adapter.parseResolve(site, fixtures.resolve("resolve/$name.json").readText()) as Resolved.Found).post, 0)
        assertNotNull(of(SiteId.X, "x-image")?.account)
        assertNull(of(SiteId.Crepu, "crepu-post")!!.account)
        assertNull(of(SiteId.Crepu, "crepu-no-url"))
    }
}
