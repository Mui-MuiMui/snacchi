package app.snacchi.workspace

import app.snacchi.tr
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val FORMAT = "snacchi-settings"

/** 前の版が読むと困る変え方をしたときだけ上げる。項目を足すだけなら上げない（知らない項目は読み飛ばす） */
private const val VERSION = 1

/**
 * 書き出すもの。形は Windows 版の `transfer.rs` と同じで、`adapters/fixtures/settings-file/` で突き合わせる。
 * ログイン情報と、最後に開いていたページは含めない
 */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class SettingsFile(
    /** ID はファイルの中だけの番号。読み込む側は、サイトと名前で自分のプロファイルに合わせる */
    val profiles: List<FileProfile>,
    val columns: List<FileColumn>,
    val settings: FileSettings,
    /** セットを使っていなければ書かない */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val sets: List<FileSet> = emptyList(),
) {
    fun toJson(): String {
        val header = mapOf("format" to JsonPrimitive(FORMAT), "version" to JsonPrimitive(VERSION))
        return WorkspaceJson.encodeToString(JsonObject(header + WorkspaceJson.encodeToJsonElement(serializer(), this).jsonObject))
    }

    companion object {
        private val lenient = Json { ignoreUnknownKeys = true }

        fun of(ws: Workspace) = SettingsFile(
            ws.profiles.map { FileProfile(it.id, it.name, it.site.id) }.putBack(ws.kept.profiles) { FileProfile(it.text("id"), it.text("name").ifEmpty { it.text("id") }, it.text("site")) },
            ws.columns.map {
                FileColumn(
                    it.profile, home = it.home, startUrl = it.startUrl, icon = it.icon, widthPx = it.widthPx, zoomPercent = it.zoomPercent,
                    autoRefreshSecs = it.autoRefreshSecs, notify = it.notify, saveLiked = it.saveLiked, set = if (ws.hasOnlyTheDefaultSet) null else it.set,
                )
            }.putBack(ws.kept.columns, ::keptColumn),
            ws.settings.run { FileSettings(null, filenameTemplate, suspendAfterSecs, discardAfterSecs, theme, quietHours, language) },
            if (ws.hasOnlyTheDefaultSet) emptyList() else ws.sets.map { FileSet(it.id, it.name) },
        )

        /** 形だけを見る。中身の矛盾は `Command.Import` の適用が調べる */
        fun parse(text: String): SettingsFile = try {
            val all = lenient.parseToJsonElement(text).jsonObject
            require(all["format"]?.jsonPrimitive?.content == FORMAT)
            if (all.getValue("version").jsonPrimitive.int > VERSION) throw WorkspaceException(tr("新しいバージョンの snacchi で書き出したファイルです。このアプリを更新してください", "This file was exported from a newer version of snacchi. Update this app first."))
            lenient.decodeFromJsonElement(serializer(), all)
        } catch (e: Exception) {
            // `SerializationException` は `IllegalArgumentException` の一種
            if (e is IllegalArgumentException || e is NoSuchElementException) throw WorkspaceException(tr("snacchi の設定ファイルではないか、壊れています", "This isn’t a snacchi settings file, or it’s corrupted"))
            throw e
        }
    }
}

/** `id` はファイルの中だけの番号 */
@Serializable
data class FileSet(val id: String, val name: String)

/** 新しい版で書き出したファイルには、この版の知らないサイトもある */
@Serializable
data class FileProfile(val id: String, val name: String, val site: String)

/** 新しい版が形を変えていても書き出せるように、読めない項目は既定の値にする */
private fun keptColumn(k: KeptItem) = FileColumn(
    k.text("profile"), home = k.text("home").ifEmpty { null }, startUrl = k.text("start_url").ifEmpty { null }, icon = k.text("icon").takeIf(::isIcon),
    widthPx = k.number("width_px") ?: COLUMN_WIDTH_DEFAULT, zoomPercent = k.number("zoom_percent") ?: ZOOM_DEFAULT,
    autoRefreshSecs = k.number("auto_refresh_secs"), notify = k.json["notify"] == JsonPrimitive(true), saveLiked = k.json["save_liked"] == JsonPrimitive(true),
    set = k.text("set").ifEmpty { null },
)

/** サイトはプロファイルで決まる */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class FileColumn(
    val profile: String,
    /** `SiteId.Web` だけが持つ */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val home: String? = null,
    /** 利用者が選んだ、最初に開くページ */
    @SerialName("start_url") @EncodeDefault(EncodeDefault.Mode.NEVER) val startUrl: String? = null,
    /** 利用者が選んだアイコン（`ColumnIcon.kt`） */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val icon: String? = null,
    @SerialName("width_px") val widthPx: Int,
    @SerialName("zoom_percent") val zoomPercent: Int,
    @SerialName("auto_refresh_secs") val autoRefreshSecs: Int? = null,
    val notify: Boolean,
    @SerialName("save_liked") @EncodeDefault(EncodeDefault.Mode.NEVER) val saveLiked: Boolean = false,
    /** セットを使っていなければ書かない。ないか、`sets` にないものなら、最初のセットに入れる */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val set: String? = null,
)

@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class FileSettings(
    /** Windows 版だけが書き、Windows 版だけが使う。Android の保存先は、入れ直すと許可が消えるので書き出さない */
    @SerialName("windows_save_root") @EncodeDefault(EncodeDefault.Mode.NEVER) val windowsSaveRoot: String? = null,
    @SerialName("filename_template") val filenameTemplate: String,
    @SerialName("suspend_after_secs") val suspendAfterSecs: Int,
    @SerialName("discard_after_secs") val discardAfterSecs: Int,
    val theme: Theme,
    @SerialName("quiet_hours") @EncodeDefault(EncodeDefault.Mode.NEVER) val quietHours: QuietHours? = null,
    @EncodeDefault(EncodeDefault.Mode.NEVER) val language: Language? = null,
)
