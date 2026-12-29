package app.snacchi

import app.snacchi.site.Adapter
import app.snacchi.site.Resolved
import app.snacchi.workspace.*
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LaterTagsTest {
    private val fixtures = File("../../adapters/fixtures")
    private fun url(n: Int) = "https://x.com/sample/status/$n"
    private fun post(n: Int, at: Long = n.toLong(), name: String? = null) = LaterPost(SiteId.X, url(n), "sample", savedAt = at, name = name)
    private fun list(json: JsonObject) = ReadLater.parse(json.toString())
    private fun json(text: String) = Json.parseToJsonElement(text)

    private fun withoutNulls(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.filterValues { it !is JsonNull }.mapValues { withoutNulls(it.value) })
        is JsonArray -> JsonArray(e.map(::withoutNulls))
        else -> e
    }

    private fun ReadLater.create(name: String, now: Long) = createTag(name, now).let { (list, id) -> list to id!! }
    private fun ReadLater.tagged(n: Int) = posts.single { it.url == url(n) }.tags.map { id -> tags.single { it.id == id }.name }.sorted()

    @Test fun editsMergeAsInTheSharedCases() {
        for (c in json(fixtures.resolve("sync/edits-cases.json").readText()).jsonArray.map { it.jsonObject }) {
            val theirs = list(c["theirs"]!!.jsonObject)
            val merged = list(c["mine"]!!.jsonObject).merge(c["theirs"]!!.jsonObject["posts"]!!.jsonArray, theirs.deleted)
            assertEquals("${c["name"]}", withoutNulls(c["after"]!!), withoutNulls(JsonArray(merged.shared)))
        }
    }

    @Test fun whenTheTimeTiesThePcWins() {
        fun of(v: String) = list(json("""{"posts":[{"site":"tag","url":"tag:01","saved_at":5,"edits":{"name":{"v":"$v","at":5}}}]}""").jsonObject)
        assertEquals("PC", of("phone").merge(json(of("PC").toJson()).jsonObject["posts"]!!.jsonArray, emptyList()).tags.single().name)
    }

    @Test fun filtersAndSearchesAsInTheSharedCases() {
        val view = json(fixtures.resolve("later-view.json").readText()).jsonObject
        fun JsonElement?.text() = this!!.jsonPrimitive.contentOrNull
        val names = view["tags"]!!.jsonArray.associate { it.jsonObject["id"].text()!! to it.jsonObject["name"].text()!! }
        val posts = view["posts"]!!.jsonArray.map { it.jsonObject }.map { p ->
            LaterPost(
                SiteId.entries.single { it.id == p["site"].text() }, p["url"].text()!!, p["account"].text(), p["text"].text(), null, 0, p["name"].text(),
                p["tags"]!!.jsonArray.map { it.jsonPrimitive.content },
            )
        }
        for (c in view["cases"]!!.jsonArray.map { it.jsonObject }) {
            val filter = LaterFilter(
                c["query"].text()!!, c["tags"]!!.jsonArray.map { it.jsonPrimitive.content }.toSet(),
                c["any"]!!.jsonPrimitive.boolean, c["untagged"]!!.jsonPrimitive.boolean, c["site"].text()?.let { id -> SiteId.entries.single { it.id == id } },
            )
            assertEquals("${c["name"]}", c["after"]!!.jsonArray.map { it.jsonPrimitive.content }, posts.matching(filter, names).map { it.url })
        }
        assertEquals(listOf(0 until 2, 3 until 5), matches("ab ab", " AB "))
        assertEquals(emptyList<IntRange>(), matches("ab", " "))
    }

    @Test fun theNumberComesFromTheName() {
        val (list, id) = ReadLater().create("  イベント\n", 100)
        assertEquals("tag:8092ea181101f149", id)
        assertEquals(listOf("イベント"), list.tags.map { it.name })
        // 同じ名前は作らない
        assertEquals(list to id, list.create("イベント", 200))
        assertNull(list.createTag(" \n", 200).second)
        assertEquals("😀".repeat(30), list.create("😀".repeat(40), 100).first.tags.first { it.id != id }.name)
        // 30 文字で切ったあとの空白は落とす
        assertEquals("あ".repeat(29), tagName("あ".repeat(29) + " いい"))
        // 名前を変えたタグが残っていれば、次の番号にする
        val renamed = list.renameTag(id, "催し", 200)!!
        val (second, other) = renamed.create("イベント", 300)
        assertEquals(tagId("イベント\n2"), other)
        assertEquals(tagId("イベント\n3"), second.renameTag(other, "展示", 400)!!.create("イベント", 500).second)
    }

    @Test fun aNameCannotBeTakenTwice() {
        val (a, first) = ReadLater().create("一", 100)
        val (b, second) = a.create("二", 100)
        assertNull(b.renameTag(second, " 一 ", 200))
        assertEquals(b, b.renameTag(first, "一", 200))
        assertEquals(b, b.renameTag(first, " ", 200))
        assertEquals("三", b.renameTag(first, "三", 50)!!.tags.single { it.id == first }.name)
    }

    @Test fun tagsAreAttachedDetachedAndRemoved() {
        val (made, id) = ReadLater().with(post(1)).with(post(2)).create("見本", 100)
        val attached = made.attach(url(1), id, 100).attach(url(2), id, 100)
        val detached = attached.detach(url(1), id, 100)
        assertEquals(listOf(listOf("見本"), emptyList()), listOf(detached.tagged(2), detached.tagged(1)))
        // 付け外しで日付と並びは変わらない
        assertEquals(listOf(2L, 1L), detached.posts.map { it.savedAt })
        // 外した記録が残るので、まだ付いている端末と合わせても戻らない
        val back = detached.merge(attached.shared, emptyList())
        assertEquals(emptyList<String>(), back.tagged(1))
        val removed = detached.removeTag(id, 200, record = true)
        assertEquals(emptyList<LaterTag>(), removed.tags)
        assertEquals(listOf(emptyList<String>(), emptyList()), removed.posts.map { it.tags })
        assertEquals(listOf(id), removed.deleted.map { it.url })
        // 削除を、まだ持っている端末に伝えても、その端末の古いタグが戻ってきても消えたまま
        assertEquals(emptyList<LaterTag>(), attached.merge(removed.shared, removed.deleted).tags)
        assertEquals(emptyList<LaterTag>(), removed.merge(attached.shared, emptyList()).tags)
    }

    @Test fun aTagCanBeRemadeRightAfterRemovingIt() {
        val (made, id) = ReadLater().with(post(1)).create("見本", 500)
        val removed = made.attach(url(1), id, 500).removeTag(id, 100, record = true)
        val (again, same) = removed.create("見本", 100)
        assertEquals(id, same)
        assertEquals(emptyList<Gone>(), again.deleted)
        val attached = again.attach(url(1), id, 100)
        assertEquals(listOf("見本"), attached.tagged(1))
        // 削除の記録を持つ相手と合わせても、作り直したほうが残る
        val merged = attached.merge(removed.shared, removed.deleted)
        assertEquals(listOf("見本"), merged.tagged(1))
        // 削除を知らない端末の色は戻らない。はじめて作るタグには色を書かない
        val coloured = made.colorTag(id, "red", 500)
        val remade = coloured.removeTag(id, 600, record = true).create("見本", 600).first
        assertNull(remade.merge(coloured.shared, emptyList()).tags.single().color)
        assertEquals(false, "color" in made.toJson())
    }

    @Test fun addingAPostAgainKeepsItsTagsAndName() {
        val (made, id) = ReadLater().with(post(1, name = "さんぷる")).create("見本", 100)
        val again = made.attach(url(1), id, 100).with(post(1, at = 300))
        assertEquals("さんぷる", again.posts.single().name)
        assertEquals(listOf("見本"), again.tagged(1))
        assertEquals("別の名前", again.with(post(1, at = 400, name = "別の名前")).posts.single().name)
    }

    @Test fun tagsAreListedByUseOrByHand() {
        var list = ReadLater().with(post(1))
        val a = list.create("一", 100).also { list = it.first }.second
        val b = list.create("二", 200).also { list = it.first }.second
        val c = list.create("三", 300).also { list = it.first }.second
        assertEquals(listOf(c, b, a), list.tags.map { it.id })
        list = list.attach(url(1), a, 400)
        assertEquals(listOf(a, c, b), list.tags.map { it.id })
        list = list.setManualOrder(true, listOf(a, c, b), 500)
        list = list.orderTags(listOf(b, a, c), 500)
        assertTrue(list.manualOrder)
        assertEquals(listOf(b, a, c), list.tags.map { it.id })
        // 順にないタグは後ろに続ける。手動の間は、使っても動かない
        val d = list.create("四", 600).also { list = it.first }.second
        assertEquals(listOf(b, a, c, d), list.attach(url(1), c, 700).tags.map { it.id })
        val recent = list.setManualOrder(false, emptyList(), 800)
        assertEquals(listOf(d, a, c, b), recent.tags.map { it.id })
        // 手動に戻すと、前の順になる
        assertEquals(listOf(b, a, c, d), recent.setManualOrder(true, recent.tags.map { it.id }, 900).tags.map { it.id })
        assertEquals(list.tags, ReadLater.parse(list.toJson()).tags)
    }

    @Test fun colorsAreKeptAsNames() {
        val (made, id) = ReadLater().create("見本", 100)
        assertEquals("red", made.colorTag(id, "red", 100).tags.single().color)
        assertNull(made.colorTag(id, "red", 100).colorTag(id, null, 100).tags.single().color)
        assertEquals(made, made.colorTag(id, null, 100))
    }

    /** 1.2.0 の合わせ方。`saved_at` の新しいほうの 1 件を丸ごと使い、知らないサイトのものも運ぶ */
    private fun old(mine: ReadLater, theirs: ReadLater): ReadLater {
        fun url(e: JsonElement) = ReadLater.urlOf(e)!!
        fun at(e: JsonElement) = e.jsonObject["saved_at"]!!.jsonPrimitive.long
        val gone = theirs.deleted.associate { it.url to it.at }
        val all = LinkedHashMap<String, JsonElement>()
        mine.shared.filter { at(it) > (gone[url(it)] ?: -1) }.forEach { all[url(it)] = it }
        val waiting = mine.deleted.associate { it.url to it.at }
        theirs.shared.filter { at(it) > (waiting[url(it)] ?: -1) }.forEach { if (all[url(it)]?.let { m -> at(m) >= at(it) } != true) all[url(it)] = it }
        return list(JsonObject(mapOf("posts" to JsonArray(all.values.toList()), "deleted" to JsonArray(emptyList()))))
    }

    @Test fun nothingIsLostWhileThePcIsStillOnTheOldVersion() {
        var pc = ReadLater().with(post(1)).with(post(2))
        var phone = pc.with(post(3, name = "さんぷる"))
        val id = phone.create("見本", 100).also { phone = it.first }.second
        phone = phone.attach(url(1), id, 100).attach(url(3), id, 100).colorTag(id, "teal", 100)
        phone = phone.setManualOrder(true, listOf(id), 100)

        fun sync() {
            pc = old(pc, phone)
            phone = phone.merge(pc.shared, pc.deleted)
        }
        sync()
        // 古い PC で入れ直すと、その 1 件は丸ごと置き換わる
        pc = pc.with(post(3, at = 200))
        sync()
        // 2 台とも新しくなった
        val upgraded = pc.merge(phone.shared, phone.deleted)
        phone = phone.merge(upgraded.shared, upgraded.deleted)
        for (list in listOf(upgraded, phone)) {
            assertEquals(listOf(3, 2, 1).map(::url), list.posts.map { it.url })
            assertEquals(listOf("見本"), list.tagged(1))
            assertEquals(listOf("見本"), list.tagged(3))
            assertEquals("さんぷる", list.posts.first().name)
            assertEquals(listOf(LaterTag(id, "見本", "teal")), list.tags)
            assertTrue(list.manualOrder)
        }
    }

    @Test fun aListSavedByTheLastVersionStillLoads() {
        val list = ReadLater.parse(fixtures.resolve("read-later.json").readText())
        assertEquals(2, list.posts.size)
        assertEquals(emptyList<LaterTag>(), list.tags)
        assertEquals(listOf(null, null), list.posts.map { it.name })
        assertTrue(list.posts.all { it.tags.isEmpty() })
    }

    @Test fun theAuthorNameIsOneShortLine() {
        val found = Adapter.parseResolve(SiteId.X, fixtures.resolve("resolve/x-image.json").readText()) as Resolved.Found
        val press = """{"resolved":${fixtures.resolve("resolve/x-image.json").readText()},"name":" 見本\n  さん "}"""
        val name = (Adapter.parsePress(SiteId.X, press) as Resolved.Found).name
        assertEquals("見本 さん", LaterPost.of(found.post, null, 0, name)!!.name)
        assertEquals("😀".repeat(100), LaterPost.of(found.post, null, 0, "😀".repeat(200))!!.name)
    }

    @Test fun theChoiceOfAllOrAnyStaysOnTheDevice() {
        val dir = java.nio.file.Files.createTempDirectory("read-later").toFile()
        val file = ReadLaterFile(File(dir, "read-later.json"))
        assertEquals(false, file.anyTag)
        file.anyTag = true
        assertEquals(true, ReadLaterFile(File(dir, "read-later.json")).anyTag)
        file.anyTag = false
        assertEquals(false, file.anyTag)
        dir.deleteRecursively()
    }
}
