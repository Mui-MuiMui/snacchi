package app.snacchi.workspace

import app.snacchi.site.WebAddress
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonIgnoreUnknownKeys
import kotlinx.serialization.json.JsonTransformingSerializer

private fun keyOf(site: SiteId, name: String) = "${site.id}:${name.lowercase()}"

/**
 * PC とそろえるプロファイル（docs/architecture.md §4.13）。SNS、名前、アイコンと、どれを同期するかを伝え、ログイン情報は伝えない。
 * 決まりは Windows 版（`share.rs`）と同じで、`adapters/fixtures/sync/` の `profile-cases.json` と `choice-cases.json` で突き合わせる
 */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonIgnoreUnknownKeys
data class SharedProfile(
    val site: SiteId,
    val name: String,
    /** 追加するときに指定した URL。`SiteId.Web` だけが持つ */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val url: String? = null,
    /** `icon` も `iconAt` もなければ、アイコンを選んだことがない。`iconAt` だけなら、サイトのマークに戻した */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val icon: String? = null,
    /** アイコンを変えた時刻（UNIX 時間の秒）。1.3.1 までに選んだものにはない */
    @SerialName("icon_at") @EncodeDefault(EncodeDefault.Mode.NEVER) val iconAt: Long? = null,
) {
    val key: String get() = keyOf(site, name)
    val hasChoice: Boolean get() = icon != null || iconAt != null

    companion object {
        /** 1 回の同期で受け取る数の上限 */
        private const val MAX_PROFILES = 100

        /** 相手から届いたもののうち、使えるもの。この版の知らないサイトのものと、同じサイトに同じ名前が 2 つあるものは除く */
        fun read(raw: List<JsonElement>): List<SharedProfile> {
            val all = raw.mapNotNull { runCatching { WorkspaceJson.decodeFromJsonElement(serializer(), it) }.getOrNull() }
                .mapNotNull { p -> trimmedName(p.name)?.let { p.copy(name = it) } }
                .map { if (it.icon != null && !isIcon(it.icon)) it.copy(icon = null, iconAt = null) else it }
                .map { p -> p.copy(url = p.url?.takeIf { p.site == SiteId.Web }?.let { (WebAddress.parse(it) as? WebAddress.Web)?.url }) }
                .take(MAX_PROFILES)
            return all.groupBy { it.key }.values.mapNotNull { it.singleOrNull() }
        }
    }
}

/** 同期のオンとオフ。`at` は変えた時刻（UNIX 時間の秒）で、どちらの端末で変えたものも、あとのほうを使う。0 は変えたことがない */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonIgnoreUnknownKeys
data class SyncSwitch(val on: Boolean, @EncodeDefault(EncodeDefault.Mode.ALWAYS) val at: Long = 0) {
    fun turned(on: Boolean, now: Long) = if (this.on == on) this else SyncSwitch(on, maxOf(now, at + 1))
}

@Serializable
enum class ChoiceState {
    @SerialName("on") On,
    @SerialName("off") Off,

    /** 同期している間に削除した。同期している相手からも削除する */
    @SerialName("deleted") Deleted,
}

/** プロファイルを同期するか。ID は端末ごとに違うので、サイトと名前で決める */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonIgnoreUnknownKeys
data class ProfileChoice(
    val site: SiteId,
    val name: String,
    val state: ChoiceState,
    val at: Long,
    /** 同期している間に名前を変えたときの、前の名前。新しい順 */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val was: List<String> = emptyList(),
) {
    val key: String get() = keyOf(site, name)
}

/** 何を同期するか。つないだ PC と同じになる。PC は、どれかの項目がないと読めない */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonIgnoreUnknownKeys
data class SyncChoices(
    /** 「あとで見る」 */
    @EncodeDefault(EncodeDefault.Mode.ALWAYS) val later: SyncSwitch = SyncSwitch(true),
    /** プロファイル。オフの間は `items` を使わないが、選んだものは残しておく */
    @EncodeDefault(EncodeDefault.Mode.ALWAYS) val profiles: SyncSwitch = SyncSwitch(false),
    /** 一度でも選んだプロファイル。ここにないものは同期しない */
    @EncodeDefault(EncodeDefault.Mode.ALWAYS) @Serializable(with = ReadableChoices::class) val items: List<ProfileChoice> = emptyList(),
) {
    fun isChosen(key: String): Boolean = items.any { it.key == key && it.state == ChoiceState.On }

    internal fun choose(site: SiteId, name: String, state: ChoiceState, now: Long, was: List<String> = emptyList()): SyncChoices {
        val key = keyOf(site, name)
        // 時計を戻しても、前の変更より後にする
        val at = maxOf(now, (items.find { it.key == key }?.at ?: -1) + 1)
        return copy(items = items.filter { it.key != key } + ProfileChoice(site, name, state, at, was))
    }
}

/** 読めないもの（この版の知らないサイトなど）だけを捨てる */
object ReadableChoices : JsonTransformingSerializer<List<ProfileChoice>>(ListSerializer(ProfileChoice.serializer())) {
    override fun transformDeserialize(element: JsonElement): JsonElement =
        JsonArray((element as JsonArray).filter { v -> runCatching { WorkspaceJson.decodeFromJsonElement(ProfileChoice.serializer(), v) }.getOrNull()?.let { trimmedName(it.name) == it.name } == true })
}

/** 同期をオンとオフにできるもの */
@Serializable
enum class SyncFeature {
    @SerialName("later") Later,
    @SerialName("profiles") Profiles,
}

/**
 * 相手に伝えるプロファイル。同期しないものも、相手の設定の画面で選べるように伝える。
 * カラムごとにアイコンが違えば、最後に選んだものを伝える
 */
val Workspace.sharedProfiles: List<SharedProfile>
    get() = profiles.map { p ->
        val mine = columns.filter { it.profile == p.id }
        val last = mine.filter { it.icon != null || it.iconAt != null }.maxByOrNull { it.iconAt ?: 0 }
        SharedProfile(p.site, p.name, mine.firstNotNullOfOrNull { it.home }, last?.icon, last?.iconAt)
    }

/** いま同期しているプロファイルか */
fun Workspace.syncs(profile: Profile): Boolean = sync.profiles.on && sync.isChosen(keyOf(profile.site, profile.name))

/** 設定の画面で、同期するかを選べるプロファイル。`onlyOnPc` は、この端末にないもの */
data class SyncRow(val site: SiteId, val name: String, val on: Boolean, val onlyOnPc: Boolean)

/** `pc` は、前の同期で PC にあったもの。どちらかで削除したものは出さない。決まりは `columnView.ts` と同じ */
fun Workspace.syncRows(pc: List<SharedProfile>): List<SyncRow> {
    val here = profiles.map { keyOf(it.site, it.name) }.toSet()
    val gone = sync.items.filter { it.state == ChoiceState.Deleted }.map { it.key }.toSet()
    return profiles.map { SyncRow(it.site, it.name, sync.isChosen(keyOf(it.site, it.name)), false) } +
        pc.filter { it.key !in here && it.key !in gone }.map { SyncRow(it.site, it.name, sync.isChosen(it.key), true) }
}

internal fun Workspace.setProfileSync(site: SiteId, name: String, on: Boolean, now: Long): Workspace =
    if (sync.isChosen(keyOf(site, name)) == on) this else copy(sync = sync.choose(site, name, if (on) ChoiceState.On else ChoiceState.Off, now))

/** 同期しているプロファイルの名前を変えた。相手でも同じものの名前を変えられるように、前の名前を残す */
internal fun Workspace.renamed(site: SiteId, old: String, new: String, now: Long): Workspace {
    val key = keyOf(site, old)
    if (key == keyOf(site, new) || !sync.isChosen(key)) return this
    val was = listOf(old) + sync.items.first { it.key == key }.was
    return copy(sync = sync.choose(site, old, ChoiceState.Off, now).choose(site, new, ChoiceState.On, now, was))
}

/** 同期しているプロファイルを削除した。プロファイルの同期をオフにしている間の削除は、相手に伝えない */
internal fun Workspace.deleted(site: SiteId, name: String, now: Long): Workspace =
    if (!sync.isChosen(keyOf(site, name))) this else copy(sync = sync.choose(site, name, if (sync.profiles.on) ChoiceState.Deleted else ChoiceState.Off, now))

/** プロファイルと、使っているカラムをなくす */
internal fun Workspace.without(profile: Profile): Workspace =
    copy(profiles = profiles - profile, columns = columns.filter { it.profile != profile.id })

/** この端末にないプロファイルの選択（削除の記録を含む）を残しておく時間。「あとで見る」の削除の記録と同じ */
private const val KEEP_SECS = 90L * 24 * 60 * 60

/** PC のほうがあとから変えたものに合わせる。どちらが先か分からなければ、PC のものにそろえる（PC は変えない） */
fun Workspace.takeShared(choices: SyncChoices, theirs: List<SharedProfile>, now: Long): Workspace {
    fun later(mine: SyncSwitch, new: SyncSwitch) = if (new.at >= mine.at) new else mine
    var ws = copy(sync = sync.copy(later = later(sync.later, choices.later), profiles = later(sync.profiles, choices.profiles)))
    if (ws.sync.profiles.on) ws = ws.takeChoices(choices.items).addShared(theirs).takeIcons(theirs)
    val here = ws.profiles.map { keyOf(it.site, it.name) }.toSet()
    return ws.copy(sync = ws.sync.copy(items = ws.sync.items.filter { it.key in here || it.at + KEEP_SECS > now }))
}

private fun Workspace.takeChoices(theirs: List<ProfileChoice>): Workspace {
    val mine = sync.items.associateBy { it.key }
    val newer = theirs.filter { c -> mine[c.key].let { it == null || c.at >= it.at } }
    var ws = this
    fun position(key: String) = ws.profiles.indexOfFirst { keyOf(it.site, it.name) == key }
    // 名前を入れ替えたときは、空いた名前から順に変わる
    while (true) {
        val (i, name) = newer.filter { it.state == ChoiceState.On && position(it.key) < 0 }.firstNotNullOfOrNull { c ->
            // この端末で同期していなかったものは、同じ名前でも変えない
            c.was.map { keyOf(c.site, it) }.firstOrNull { position(it) >= 0 && sync.isChosen(it) }?.let { position(it) to c.name }
        } ?: break
        ws = ws.copy(profiles = ws.profiles.mapIndexed { at, p -> if (at == i) p.copy(name = name) else p })
    }
    for (c in newer) if (c.state == ChoiceState.Deleted && sync.isChosen(c.key)) ws.profiles.getOrNull(position(c.key))?.let { ws = ws.without(it) }
    val replaced = newer.map { it.key }.toSet()
    return ws.copy(sync = ws.sync.copy(items = ws.sync.items.filter { it.key !in replaced } + newer))
}

/** 同期するもののうち、この端末にないプロファイルとカラムを作る */
private fun Workspace.addShared(theirs: List<SharedProfile>): Workspace = theirs.fold(this) { ws, p ->
    if (!sync.isChosen(p.key) || ws.profiles.any { keyOf(it.site, it.name) == p.key } || (p.site == SiteId.Web && p.url == null)) return@fold ws
    val made = ws.apply(Command.CreateProfile(p.site, p.name))
    val id = made.profiles.last().id
    made.apply(if (p.url != null) Command.AddWebColumn(p.url, id) else Command.AddColumn(p.site, id))
}

/** 同じプロファイルに、わざと別のアイコンを付けたカラムは変えない */
private fun Workspace.takeIcons(theirs: List<SharedProfile>): Workspace {
    val byKey = theirs.filter { it.hasChoice && sync.isChosen(it.key) }.associateBy { it.key }
    val changed = sharedProfiles.zip(profiles).mapNotNull { (mine, profile) ->
        val new = byKey[mine.key] ?: return@mapNotNull null
        if (mine.hasChoice && (new.iconAt ?: 0) < (mine.iconAt ?: 0)) null else profile.id to (mine to new)
    }.toMap()
    return copy(columns = columns.map { c ->
        val (mine, new) = changed[c.profile] ?: return@map c
        if (c.icon == mine.icon) c.copy(icon = new.icon, iconAt = new.iconAt) else c
    })
}
