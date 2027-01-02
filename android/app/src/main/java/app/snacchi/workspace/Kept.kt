package app.snacchi.workspace

import app.snacchi.media.settleTemplate
import app.snacchi.plural
import app.snacchi.tr
import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.elementNames
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonTransformingSerializer
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject

/**
 * この版が知らないサイトのカラムとプロファイル。使えないが、保存ファイルの元の形のまま持っておき、同じ場所に書き戻す。
 * 新しい版で開けば、また使える。Windows 版の `kept.rs` と同じ動きで、`adapters/fixtures/newer-workspace.json` で突き合わせる
 */
data class Kept(val columns: List<KeptItem> = emptyList(), val profiles: List<KeptItem> = emptyList())

/** `index` は元の並びでの位置 */
data class KeptItem(val index: Int, val json: JsonObject) {
    /** 文字列の項目。なければ空 */
    fun text(key: String): String = (json[key] as? JsonPrimitive)?.takeIf { it.isString }?.content.orEmpty()
    fun number(key: String): Int? = (json[key] as? JsonPrimitive)?.takeIf { !it.isString }?.contentOrNull?.toIntOrNull()?.takeIf { it >= 0 }
}

private val noFields = JsonObject(emptyMap())

private fun isKept(item: JsonElement): Boolean {
    val site = (item as? JsonObject)?.get("site") as? JsonPrimitive ?: return false
    return site.isString && SiteId.entries.none { it.id == site.content }
}

/** 保存ファイルを読む。新しい版が書いた、知らないサイトのものと知らない項目は、使わずに持っておく */
fun workspaceFrom(file: JsonElement): Workspace {
    val all = file.jsonObject
    fun kept(key: String) = (all[key] as? JsonArray).orEmpty().mapIndexedNotNull { i, item -> if (isKept(item)) KeptItem(i, item.jsonObject) else null }
    val usable = all.mapValues { (key, value) -> if ((key == "columns" || key == "profiles") && value is JsonArray) JsonArray(value.filterNot(::isKept)) else value }
    val ws = WorkspaceJson.decodeFromJsonElement(Workspace.serializer(), JsonObject(usable))
    val settings = ws.settings.copy(filenameTemplate = settleTemplate(ws.settings.filenameTemplate))
    return ws.copy(settings = settings, kept = Kept(kept("columns"), kept("profiles"))).checked()
}

/** 保存ファイルの形 */
fun Workspace.toFile(): JsonObject {
    var all = WorkspaceJson.encodeToJsonElement(Workspace.serializer(), this).jsonObject
    // セットを使っていなければ、前の版と同じ形のまま書く
    if (hasOnlyTheDefaultSet) {
        val columns = JsonArray((all["columns"] as JsonArray).map { JsonObject(it.jsonObject - "set") })
        all = JsonObject(all - "sets" - "current_set" + ("columns" to columns))
    }
    if (sync == SyncChoices()) all = JsonObject(all - "sync")
    // 0.2.0 までの版は、知らない項目があると設定全体を読めない。使っていなければ書かない
    val unused = listOfNotNull("quiet_hours".takeIf { settings.quietHours == QuietHours() }, "language".takeIf { settings.language == Language.System })
    all = JsonObject(all + ("settings" to JsonObject(all.getValue("settings").jsonObject - unused.toSet())))
    fun woven(key: String, kept: List<KeptItem>) = key to JsonArray((all[key] as JsonArray).putBack(kept) { it.json })
    return JsonObject(all + woven("columns", kept.columns) + woven("profiles", kept.profiles))
}

/** 元の位置に戻す。`kept` は位置の順に並んでいること。カラムが減って位置がなければ、最後に置く */
fun <T> List<T>.putBack(kept: List<KeptItem>, make: (KeptItem) -> T): List<T> =
    toMutableList().apply { kept.forEach { add(minOf(it.index, size), make(it)) } }

/** 見えないカラムがあることを知らせる文。なければ null */
val Workspace.keptNotice: String?
    get() = kept.columns.size.takeIf { it > 0 }?.let { tr("このバージョンでは開けないカラムが $it 個あります。新しいバージョンの snacchi で開けます", "${plural(it, "column")} can’t be opened in this version. Update snacchi to use them.") }

/** 新しい版が書いた、この版の知らない項目を `unknown` に入れておき、書くときに元の場所へ戻す */
abstract class KeepUnknown<T : Any>(private val inner: KSerializer<T>) : JsonTransformingSerializer<T>(inner) {
    override fun transformDeserialize(element: JsonElement): JsonElement {
        val names = inner.descriptor.elementNames.toSet() - FIELD
        val (known, unknown) = element.jsonObject.entries.partition { it.key in names }
        return JsonObject(known.associate { it.toPair() } + (FIELD to JsonObject(unknown.associate { it.toPair() })))
    }

    override fun transformSerialize(element: JsonElement): JsonElement =
        JsonObject(element.jsonObject - FIELD + (element.jsonObject[FIELD] ?: noFields).jsonObject)

    private companion object {
        const val FIELD = "unknown"
    }
}
