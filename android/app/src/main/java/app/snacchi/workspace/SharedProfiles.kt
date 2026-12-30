package app.snacchi.workspace

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/**
 * PC とそろえるプロファイル（docs/architecture.md §4.13）。SNS、名前、アイコンだけを伝え、カラムとログイン情報は伝えない。
 * 決まりは Windows 版（`share.rs`）と同じで、`adapters/fixtures/sync/profile-cases.json` で突き合わせる
 */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class SharedProfile(
    val site: SiteId,
    val name: String,
    /** `icon` も `iconAt` もなければ、アイコンを選んだことがない。`iconAt` だけなら、サイトのマークに戻した */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val icon: String? = null,
    /** アイコンを変えた時刻（UNIX 時間の秒）。1.3.1 までに選んだものにはない */
    @SerialName("icon_at") @EncodeDefault(EncodeDefault.Mode.NEVER) val iconAt: Long? = null,
) {
    val key: String get() = "${site.id}:${name.lowercase()}"
    val hasChoice: Boolean get() = icon != null || iconAt != null

    companion object {
        /** 1 回の同期で受け取る数の上限 */
        private const val MAX_PROFILES = 100

        /** 相手から届いたもののうち、使えるもの。この版の知らないサイトのものと、同じサイトに同じ名前が 2 つあるものは除く */
        fun read(raw: List<JsonElement>): List<SharedProfile> {
            val all = raw.mapNotNull { runCatching { WorkspaceJson.decodeFromJsonElement(serializer(), it) }.getOrNull() }
                .mapNotNull { p -> trimmedName(p.name)?.let { p.copy(name = it) } }
                .filter { it.site != SiteId.Web }
                .map { if (it.icon != null && !isIcon(it.icon)) it.copy(icon = null, iconAt = null) else it }
                .take(MAX_PROFILES)
            return all.groupBy { it.key }.values.mapNotNull { it.singleOrNull() }
        }
    }
}

/** 相手に伝えるプロファイル。カラムごとにアイコンが違えば、最後に選んだものを伝える */
val Workspace.sharedProfiles: List<SharedProfile>
    get() = profiles.filter { it.site != SiteId.Web }.map { p ->
        val last = columns.filter { it.profile == p.id && (it.icon != null || it.iconAt != null) }.maxByOrNull { it.iconAt ?: 0 }
        SharedProfile(p.site, p.name, last?.icon, last?.iconAt)
    }

/**
 * PC のほうがあとから変えたアイコンに合わせる。どちらが先か分からなければ、PC のものにそろえる（PC は変えない）。
 * 同じプロファイルに、わざと別のアイコンを付けたカラムは変えない
 */
fun Workspace.takeIcons(theirs: List<SharedProfile>): Workspace {
    val byKey = theirs.filter { it.hasChoice }.associateBy { it.key }
    val changed = sharedProfiles.zip(profiles.filter { it.site != SiteId.Web }).mapNotNull { (mine, profile) ->
        val new = byKey[mine.key] ?: return@mapNotNull null
        if (mine.hasChoice && (new.iconAt ?: 0) < (mine.iconAt ?: 0)) null else profile.id to (mine to new)
    }.toMap()
    return copy(columns = columns.map { c ->
        val (mine, new) = changed[c.profile] ?: return@map c
        if (c.icon == mine.icon) c.copy(icon = new.icon, iconAt = new.iconAt) else c
    })
}

/** PC にあって、この端末にないプロファイル */
fun Workspace.onlyOnPc(pc: List<SharedProfile>): List<SharedProfile> {
    val here = sharedProfiles.map { it.key }.toSet()
    return pc.filter { it.key !in here }
}
