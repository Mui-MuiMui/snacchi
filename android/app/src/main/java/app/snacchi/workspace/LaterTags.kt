package app.snacchi.workspace

import java.security.MessageDigest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.longOrNull

// 「あとで見る」のタグと並べ方（docs/architecture.md §4.12）。どれも、変えた一覧を返す

/** `color` は `design/tokens.json` の `tag` の名前。色なしは null */
data class LaterTag(val id: String, val name: String, val color: String?)

private const val TAG_SITE = "tag"
private const val ORDER_URL = "tag-order"
private const val PREFIX = "tag:"
private const val MAX_TAG = 30

/** 後から変えられる値と、変えた時刻 */
internal class Edit(val json: JsonObject, val v: JsonElement, val at: Long)

/** 形の合うものだけ */
internal fun editsOf(item: JsonElement?): Map<String, Edit> {
    val edits = (item as? JsonObject)?.get("edits") as? JsonObject ?: return emptyMap()
    return buildMap {
        for ((key, value) in edits) {
            if (value !is JsonObject) continue
            val at = (value["at"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull ?: continue
            put(key, Edit(value, value["v"] ?: continue, at))
        }
    }
}

private fun JsonElement?.string() = (this as? JsonPrimitive)?.takeIf { it.isString }?.content
private fun JsonElement?.isTrue() = (this as? JsonPrimitive)?.takeIf { !it.isString }?.booleanOrNull == true
private fun JsonElement.isTag() = (this as? JsonObject)?.get("site").string() == TAG_SITE

internal fun attachedTags(item: JsonElement): List<String> = editsOf(item).filter { it.key.startsWith(PREFIX) && it.value.v.isTrue() }.keys.toList()

private fun orderItem(items: List<JsonElement>) = items.find { ReadLater.urlOf(it) == ORDER_URL }

internal fun manualIn(items: List<JsonElement>): Boolean = editsOf(orderItem(items))["manual"]?.v.isTrue()

private fun orderIn(items: List<JsonElement>): List<String> = (editsOf(orderItem(items))["order"]?.v as? JsonArray)?.mapNotNull { it.string() }.orEmpty()

/** 最近使った順（同じなら番号の順）。手動なら `order` の順で、そこにないものは後ろに続ける */
internal fun tagsIn(items: List<JsonElement>): List<LaterTag> {
    val recent = items.filter { it.isTag() }.mapNotNull { item ->
        val id = ReadLater.urlOf(item) ?: return@mapNotNull null
        val edits = editsOf(item)
        val name = edits["name"]?.v.string() ?: return@mapNotNull null
        LaterTag(id, name, edits["color"]?.v.string()) to (edits["used"]?.at ?: 0)
    }.sortedWith(compareByDescending<Pair<LaterTag, Long>> { it.second }.thenBy { it.first.id }).map { it.first }
    if (!manualIn(items)) return recent
    val at = orderIn(items).withIndex().associate { it.value to it.index }
    return recent.sortedBy { at[it.id] ?: Int.MAX_VALUE }
}

/** タグの名前として使える形。空なら null */
fun tagName(name: String): String? = oneLine(name, MAX_TAG)?.trimEnd()

internal fun tagId(seed: String) = PREFIX + MessageDigest.getInstance("SHA-256").digest(seed.toByteArray()).take(8).joinToString("") { "%02x".format(it) }

/** 値を変える。時刻は、今と「前の時刻＋1」の大きいほう。`floor` より前にはしない */
private fun JsonObject.stamped(key: String, v: JsonElement, now: Long, floor: Long = 0): JsonObject {
    val at = maxOf(now, floor, editsOf(this)[key]?.let { it.at + 1 } ?: 0)
    val edits = (this["edits"] as? JsonObject).orEmpty() + (key to JsonObject(mapOf("v" to v, "at" to JsonPrimitive(at))))
    return JsonObject(this + ("edits" to JsonObject(edits)))
}

/** タグと並べ方の `saved_at` は、いちばん新しい変更の時刻 */
private fun JsonObject.dated(): JsonObject =
    JsonObject(this + ("saved_at" to JsonPrimitive(maxOf(ReadLater.savedAtOf(this) ?: 0, editsOf(this).values.maxOfOrNull { it.at } ?: 0))))

private fun ReadLater.change(url: String, edit: (JsonObject) -> JsonObject) =
    copy(items = items.map { if (it is JsonObject && ReadLater.urlOf(it) == url) edit(it) else it })

private fun ReadLater.isAttached(url: String, tag: String) = posts.any { it.url == url && tag in it.tags }

fun ReadLater.attach(url: String, tag: String, now: Long): ReadLater {
    if (tags.none { it.id == tag } || posts.none { it.url == url } || isAttached(url, tag)) return this
    return change(url) { it.stamped(tag, JsonPrimitive(true), now) }
        .change(tag) { it.stamped("used", JsonPrimitive(true), now).dated() }
}

fun ReadLater.detach(url: String, tag: String, now: Long): ReadLater =
    if (!isAttached(url, tag)) this else change(url) { it.stamped(tag, JsonPrimitive(false), now) }

/** 同じ名前のタグがあれば、それを返す。名前が空なら番号は null */
fun ReadLater.createTag(name: String, now: Long): Pair<ReadLater, String?> {
    val clean = tagName(name) ?: return this to null
    tags.find { it.name == clean }?.let { return this to it.id }
    val taken = items.mapNotNull(ReadLater::urlOf).toSet()
    val id = generateSequence(1) { it + 1 }.map { tagId(if (it == 1) clean else "$clean\n$it") }.first { it !in taken }
    // 削除したタグを作り直すときは、削除より後にする。まだ削除を知らない端末の色が戻らないように、色なしにする
    val floor = deleted.find { it.url == id }?.let { it.at + 1 }
    var item = JsonObject(mapOf("site" to JsonPrimitive(TAG_SITE), "url" to JsonPrimitive(id)))
        .stamped("name", JsonPrimitive(clean), now, floor ?: 0).stamped("used", JsonPrimitive(true), now, floor ?: 0)
    if (floor != null) item = item.stamped("color", JsonNull, now, floor)
    return copy(items = items + item.dated(), deleted = deleted.filter { it.url != id }) to id
}

/** 同じ名前のタグがほかにあれば null */
fun ReadLater.renameTag(tag: String, name: String, now: Long): ReadLater? {
    val clean = tagName(name) ?: return this
    if (tags.any { it.id != tag && it.name == clean }) return null
    if (tags.none { it.id == tag && it.name != clean }) return this
    return change(tag) { it.stamped("name", JsonPrimitive(clean), now).dated() }
}

fun ReadLater.colorTag(tag: String, color: String?, now: Long): ReadLater =
    if (tags.none { it.id == tag && it.color != color }) this else change(tag) { it.stamped("color", color?.let(::JsonPrimitive) ?: JsonNull, now).dated() }

/** すべての投稿から外して、削除する。`record` は、つないだ PC に削除を伝えるか */
fun ReadLater.removeTag(tag: String, now: Long, record: Boolean): ReadLater =
    posts.filter { tag in it.tags }.fold(this) { list, post -> list.detach(post.url, tag, now) }.without(tag, now, record)

private fun ReadLater.changeOrder(edit: (JsonObject) -> JsonObject): ReadLater {
    if (orderItem(items) != null) return change(ORDER_URL) { edit(it).dated() }
    val item = JsonObject(mapOf("site" to JsonPrimitive("tag_order"), "url" to JsonPrimitive(ORDER_URL)))
    return copy(items = items + edit(item).dated())
}

private fun ids(order: List<String>) = JsonArray(order.map(::JsonPrimitive))

/** 並べ方を変える。初めて手動にするときは、`shown`（そのときの画面の並び）を順にする */
fun ReadLater.setManualOrder(manual: Boolean, shown: List<String>, now: Long): ReadLater {
    if (manual == manualOrder) return this
    return changeOrder {
        val next = it.stamped("manual", JsonPrimitive(manual), now)
        if (manual && "order" !in editsOf(next)) next.stamped("order", ids(shown), now) else next
    }
}

/** 手動で並べ替える。この端末で出していない番号は、後ろに残す */
fun ReadLater.orderTags(shown: List<String>, now: Long): ReadLater =
    changeOrder { it.stamped("order", ids(shown + (orderIn(items) - shown.toSet())), now) }
