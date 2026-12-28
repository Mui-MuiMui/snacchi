package app.snacchi

import app.snacchi.site.Adapter
import app.snacchi.site.Resolved
import app.snacchi.workspace.LaterPost
import app.snacchi.workspace.ReadLater
import app.snacchi.workspace.ReadLaterFile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.excerpt
import java.io.File
import java.nio.file.Files
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class ReadLaterTest {
    private val fixtures = File("../../adapters/fixtures")
    private fun post(n: Int) = LaterPost(SiteId.X, "https://x.com/sample/status/$n", "sample", savedAt = 0)
    private fun items(json: String) = Json.parseToJsonElement(json).jsonObject["posts"]!!.jsonArray.toList()

    @Test fun theNewestComesFirstAndTheSamePostIsKeptOnce() {
        val list = listOf(1, 2, 1).fold(ReadLater()) { l, n -> l.with(post(n)) }
        assertEquals(listOf(post(1), post(2)), ReadLater.parse(list.toJson()).posts)
        assertEquals(listOf(post(2)), list.without(post(1).url, 0, record = false).posts)
    }

    @Test fun whatANewerVersionWroteIsKept() {
        val sample = fixtures.resolve("read-later.json").readText()
        val list = ReadLater.parse(sample)
        assertEquals(listOf("https://x.com/sample/status/100", "https://crepu.net/post/100"), list.posts.map { it.url })
        assertEquals(listOf("本文の書き出し", null), list.posts.map { it.text })
        assertEquals(items(sample).drop(1), items(list.without("https://x.com/sample/status/100", 0, record = false).toJson()))
    }

    @Test fun thePictureStaysWithThePostUntilItIsRemoved() {
        val dir = Files.createTempDirectory("read-later").toFile()
        val file = ReadLaterFile(File(dir, "read-later.json"))
        val name = file.saveThumb(post(1).url, byteArrayOf(1))
        val list = ReadLater().with(post(1)).with(post(2)).withThumb(post(1).url, name)
        assertEquals(listOf(null, name), list.posts.map { it.thumb })
        // もう一度入れて、今度は画像を取れなくても、前の画像が残る
        assertEquals(listOf(name, null), list.with(post(1)).posts.map { it.thumb })
        assertTrue(file.thumb(name).exists())
        file.removeThumb(post(1).url)
        assertFalse(file.thumb(name).exists())
        dir.deleteRecursively()
    }

    @Test fun theTextIsOneShortLine() {
        assertEquals("一行目 二行目", excerpt(" 一行目\n\n二行目 "))
        assertEquals("😀".repeat(200), excerpt("😀".repeat(300)))
        assertNull(excerpt(" \n"))
    }

    @Test fun aBrokenFileIsNotReadAsEmpty() {
        for (text in listOf("{ not json", "[]", "{}")) assertThrows(IllegalArgumentException::class.java) { ReadLater.parse(text) }
    }

    @Test fun crepuKeepsNoAccount() {
        fun of(site: SiteId, name: String) = LaterPost.of((Adapter.parseResolve(site, fixtures.resolve("resolve/$name.json").readText()) as Resolved.Found).post, null, 0)
        assertNotNull(of(SiteId.X, "x-image")?.account)
        assertNull(of(SiteId.Crepu, "crepu-post")!!.account)
        assertNull(of(SiteId.Crepu, "crepu-no-url"))
    }
}
