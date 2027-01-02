package app.snacchi.workspace

import app.snacchi.Langs
import app.snacchi.media.TemplateException
import app.snacchi.media.settleTemplate
import app.snacchi.media.validateTemplate
import app.snacchi.site.PostLink
import app.snacchi.site.WebAddress
import app.snacchi.tr
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** ワークスペースを変える手段はこれだけ。形は Windows 版の `WorkspaceCommand` と同じ */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
sealed interface Command {
    /** `set` がなければ、今のセットに足す */
    @Serializable @SerialName("add_column")
    data class AddColumn(val site: SiteId, val profile: String, @EncodeDefault(EncodeDefault.Mode.NEVER) val set: String? = null) : Command

    /** `SiteId.Web` のカラムを足す */
    @Serializable @SerialName("add_web_column")
    data class AddWebColumn(val url: String, val profile: String, @EncodeDefault(EncodeDefault.Mode.NEVER) val set: String? = null) : Command

    @Serializable @SerialName("remove_column")
    data class RemoveColumn(val id: String) : Command

    /** `to` は、そのカラムのセットの中での位置 */
    @Serializable @SerialName("move_column")
    data class MoveColumn(val id: String, val to: Int) : Command

    @Serializable @SerialName("set_column_width")
    data class SetColumnWidth(val id: String, @SerialName("width_px") val widthPx: Int) : Command

    @Serializable @SerialName("set_column_zoom")
    data class SetColumnZoom(val id: String, val percent: Int) : Command

    @Serializable @SerialName("set_auto_refresh")
    data class SetAutoRefresh(val id: String, @SerialName("every_secs") val everySecs: Int?) : Command

    @Serializable @SerialName("set_notify")
    data class SetNotify(val id: String, val on: Boolean) : Command

    @Serializable @SerialName("set_save_liked")
    data class SetSaveLiked(val id: String, val on: Boolean) : Command

    /** `url` を、起動したときと「ホーム」で開くページにする。null なら指定をやめる */
    @Serializable @SerialName("set_start_page")
    data class SetStartPage(val id: String, val url: String?) : Command

    /** `icon` は小さな WebP の data URL（`ColumnIcon.kt`）。null ならサイトのマークに戻す */
    @Serializable @SerialName("set_column_icon")
    data class SetColumnIcon(val id: String, val icon: String?) : Command

    /** 別のセットの最後に移す */
    @Serializable @SerialName("move_column_to_set")
    data class MoveColumnToSet(val id: String, val set: String) : Command

    /** 同じプロファイルの同じカラムを、別のセットの最後にも作る */
    @Serializable @SerialName("copy_column_to_set")
    data class CopyColumnToSet(val id: String, val set: String) : Command

    /** セットを足して、それに切り替える。`copyCurrent` なら、今のセットのカラムのコピーを入れる */
    @Serializable @SerialName("add_set")
    data class AddSet(val name: String, @SerialName("copy_current") val copyCurrent: Boolean) : Command

    @Serializable @SerialName("rename_set")
    data class RenameSet(val id: String, val name: String) : Command

    @Serializable @SerialName("move_set")
    data class MoveSet(val id: String, val to: Int) : Command

    /** 中のカラムも閉じる */
    @Serializable @SerialName("delete_set")
    data class DeleteSet(val id: String) : Command

    @Serializable @SerialName("switch_set")
    data class SwitchSet(val id: String) : Command

    @Serializable @SerialName("create_profile")
    data class CreateProfile(val site: SiteId, val name: String) : Command

    @Serializable @SerialName("rename_profile")
    data class RenameProfile(val id: String, val name: String) : Command

    /** 使っているカラムも閉じ、ログイン情報も消す */
    @Serializable @SerialName("delete_profile")
    data class DeleteProfile(val id: String) : Command

    @Serializable @SerialName("set_sync_feature")
    data class SetSyncFeature(val feature: SyncFeature, val on: Boolean) : Command

    /** この端末になく、つないだ PC にだけあるプロファイルも選べる */
    @Serializable @SerialName("set_profile_sync")
    data class SetProfileSync(val profiles: List<ProfileName>, val on: Boolean) : Command

    @Serializable @SerialName("update_settings")
    data class UpdateSettings(val settings: Settings) : Command

    /** カラムと設定を、書き出したファイルのものに入れ替える。プロファイルは消さない（ログイン情報を失わないため） */
    @Serializable @SerialName("import")
    data class Import(val file: SettingsFile) : Command
}

class WorkspaceException(message: String) : Exception(message)

private const val MAX_NAME = 64

private fun now() = System.currentTimeMillis() / 1000

/** 検査に通らなければ例外を投げ、ワークスペースは変わらない */
fun Workspace.apply(cmd: Command): Workspace = when (cmd) {
    is Command.AddColumn -> add(cmd.site, cmd.profile, cmd.site.home ?: fail(tr("開けない URL です", "This URL can’t be opened")), null, cmd.set)
    is Command.AddWebColumn -> {
        // 対応サイトの URL は、画面が先に見分けて、そのサイトのカラムとして足す
        val url = (WebAddress.parse(cmd.url) as? WebAddress.Web)?.url ?: fail(tr("開けない URL です", "This URL can’t be opened"))
        add(SiteId.Web, cmd.profile, url, url, cmd.set)
    }
    is Command.RemoveColumn -> {
        column(cmd.id)
        copy(columns = columns.filter { it.id != cmd.id })
    }
    is Command.MoveColumn -> {
        val c = column(cmd.id)
        // 同じセットのカラムだけを数えた位置に、いまあるカラムの場所へ入れる
        val at = columns.indices.filter { columns[it].set == c.set }.getOrNull(cmd.to) ?: fail(tr("移動先が範囲外です", "Can’t move it there"))
        copy(columns = (columns - c).toMutableList().apply { add(at, c) })
    }
    is Command.SetColumnWidth -> update(cmd.id) { it.copy(widthPx = cmd.widthPx.coerceIn(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX)) }
    is Command.SetColumnZoom -> update(cmd.id) { it.copy(zoomPercent = cmd.percent.coerceIn(ZOOM_MIN, ZOOM_MAX)) }
    is Command.SetAutoRefresh -> {
        if (cmd.everySecs != null && cmd.everySecs < 1) fail(tr("自動更新の間隔は 1 秒以上にしてください", "The auto-refresh interval must be at least 1 second"))
        update(cmd.id) { it.copy(autoRefreshSecs = cmd.everySecs) }
    }
    is Command.SetNotify -> update(cmd.id) { it.copy(notify = cmd.on) }
    is Command.SetSaveLiked -> update(cmd.id) { it.copy(saveLiked = cmd.on) }
    is Command.SetStartPage -> {
        val url = cmd.url?.let { startPage(column(cmd.id).site, it) }
        update(cmd.id) { it.copy(startUrl = url) }
    }
    is Command.SetColumnIcon -> {
        if (cmd.icon != null && !isIcon(cmd.icon)) fail(tr("この画像は、アイコンにできません", "This image can’t be used as an icon"))
        // 時計を戻しても、前の変更より後にする
        update(cmd.id) { if (it.icon == cmd.icon) it else it.copy(icon = cmd.icon, iconAt = maxOf(now(), (it.iconAt ?: -1) + 1)) }
    }
    is Command.MoveColumnToSet -> {
        val c = column(cmd.id)
        val to = set(cmd.set).id
        if (c.set == to) this else copy(columns = columns - c + c.copy(set = to))
    }
    is Command.CopyColumnToSet -> copyColumn(column(cmd.id), set(cmd.set).id)
    is Command.AddSet -> {
        val used = sets.map { it.id } + kept.columns.map { it.text("set") }
        val set = ColumnSet("s${nextNumber(used, "s")}", checkedSetName(cmd.name, null))
        val copied = if (cmd.copyCurrent) shown else emptyList()
        copied.fold(copy(sets = sets + set, currentSet = set.id)) { ws, c -> ws.copyColumn(c, set.id) }
    }
    is Command.RenameSet -> {
        set(cmd.id)
        val name = checkedSetName(cmd.name, cmd.id)
        copy(sets = sets.map { if (it.id == cmd.id) it.copy(name = name) else it })
    }
    is Command.MoveSet -> {
        val s = set(cmd.id)
        if (cmd.to !in sets.indices) fail(tr("移動先が範囲外です", "Can’t move it there"))
        copy(sets = (sets - s).toMutableList().apply { add(cmd.to, s) })
    }
    is Command.DeleteSet -> {
        val at = sets.indexOf(set(cmd.id))
        if (sets.size == 1) fail(tr("最後のセットは削除できません", "The last set can’t be deleted"))
        val left = sets.filter { it.id != cmd.id }
        // 知らないサイトのカラムは画面に出せず、確かめてもらえないので消さない。知る版が読むときに、そのときのセットに入る
        copy(sets = left, currentSet = if (currentSet == cmd.id) left[at.coerceAtMost(left.lastIndex)].id else currentSet, columns = columns.filter { it.set != cmd.id })
    }
    is Command.SwitchSet -> copy(currentSet = set(cmd.id).id)
    is Command.CreateProfile -> {
        val name = checkedName(cmd.site, cmd.name, null)
        val seq = lastProfileNumber + 1 // 消した番号は使い回さない
        copy(profiles = profiles + Profile("p$seq", name, cmd.site), profileSeq = seq)
    }
    is Command.RenameProfile -> {
        val p = profile(cmd.id)
        val name = checkedName(p.site, cmd.name, p.id)
        copy(profiles = profiles.map { if (it.id == p.id) it.copy(name = name) else it }).renamed(p.site, p.name, name, now())
    }
    is Command.DeleteProfile -> {
        val p = profile(cmd.id)
        without(p).deleted(p.site, p.name, now())
    }
    is Command.SetSyncFeature -> copy(
        sync = when (cmd.feature) {
            SyncFeature.Later -> sync.copy(later = sync.later.turned(cmd.on, now()))
            SyncFeature.Profiles -> sync.copy(profiles = sync.profiles.turned(cmd.on, now()))
        },
    )
    is Command.SetProfileSync -> cmd.profiles.fold(this) { ws, p -> ws.setProfileSync(p.site, trimmedName(p.name) ?: fail(BAD_PROFILE_NAME), cmd.on, now()) }
    is Command.UpdateSettings -> {
        copy(settings = cmd.settings.checked()).withDefaultSetNamed()
    }
    is Command.Import -> import(cmd.file)
}

private fun Workspace.import(file: SettingsFile): Workspace {
    if (file.profiles.distinctBy { it.id }.size != file.profiles.size) fail(tr("プロファイル ID が重複しています", "Duplicate profile ID"))
    val names = file.profiles.map { trimmedName(it.name) ?: fail(BAD_PROFILE_NAME) }
    file.profiles.indices.groupBy { file.profiles[it].site }.values.forEach { same ->
        for (a in same) for (b in same) if (a < b && names[a].equals(names[b], ignoreCase = true)) fail(tr("同じ名前のプロファイルがあります", "A profile with this name already exists"))
    }
    if (file.sets.distinctBy { it.id }.size != file.sets.size) fail(tr("セット ID が重複しています", "Duplicate set ID"))
    val newSets = file.sets.fold(Workspace(sets = emptyList())) { w, s -> w.apply(Command.AddSet(s.name, copyCurrent = false)) }.sets.ifEmpty { listOf(ColumnSet()) }
    val setOf = file.sets.map { it.id }.zip(newSets.map { it.id }).toMap()
    var next = copy(sets = newSets, currentSet = newSets[0].id, columns = emptyList(), kept = kept.copy(columns = emptyList()))
    // ファイルの中の ID → この端末のプロファイルの ID。サイトと名前が同じなら、今のログインをそのまま使う
    val mine = file.profiles.zip(names).associate { (p, name) ->
        val site = SiteId.entries.find { it.id == p.site }
        val known = if (site != null) {
            profiles.find { it.site == site && it.name.equals(name, ignoreCase = true) }?.id
        } else {
            kept.profiles.find { it.text("site") == p.site && it.text("name").equals(name, ignoreCase = true) }?.text("id")
        }
        if (known == null) next = if (site != null) next.apply(Command.CreateProfile(site, name)) else next.keepProfile(p.site, name)
        p.id to ((site to p.site) to (known ?: "p${next.profileSeq}"))
    }
    // 閉じるカラムの ID は使い回さない。WebView と通知が、前のカラムのものと混ざらないように
    val first = nextNumber(columnIds, "c")
    file.columns.forEachIndexed { i, c ->
        val (site, profile) = mine[c.profile] ?: fail(tr("プロファイルが見つかりません", "Profile not found"))
        // 対応サイトが増えたあとに、前の版で書き出した URL のカラムも読めるように、対応サイトの URL も受け取る
        val home = c.home?.let {
            when (val a = WebAddress.parse(it)) {
                is WebAddress.Web -> a.url
                is WebAddress.Supported -> a.link.url
                WebAddress.Invalid -> fail(tr("開けない URL です", "This URL can’t be opened"))
            }
        }
        if (c.autoRefreshSecs != null && c.autoRefreshSecs < 1) fail(tr("自動更新の間隔は 1 秒以上にしてください", "The auto-refresh interval must be at least 1 second"))
        if (c.widthPx < 0 || c.zoomPercent < 0) fail(tr("幅か拡大率が不正です", "Invalid width or zoom"))
        val id = "c${first + i}"
        val (usable, name) = site
        val set = setOf[c.set] ?: next.currentSet
        // アイコンだけのために、設定全体を断らない
        val icon = c.icon?.takeIf(::isIcon)
        next = if (usable != null) {
            if ((home == null) == (usable.home == null)) fail(tr("カラムのサイトと最初の URL が一致しません", "A column’s site doesn’t match its first URL"))
            val start = c.startUrl?.let { startPage(usable, it) }
            next.copy(
                columns = next.columns + Column(
                    id, usable, profile, start ?: usable.home ?: home.orEmpty(), home = home, startUrl = start, icon = icon,
                    widthPx = c.widthPx, zoomPercent = c.zoomPercent, autoRefreshSecs = c.autoRefreshSecs, notify = c.notify, saveLiked = c.saveLiked, set = set,
                ),
            )
        } else {
            // 最初の URL は分からない。空にしておくと、このサイトを知る版が読むときに入れる
            val json = buildJsonObject {
                put("id", id)
                put("site", name)
                put("profile", profile)
                put("url", home.orEmpty())
                if (home != null) put("home", home)
                if (c.startUrl != null) put("start_url", c.startUrl)
                if (icon != null) put("icon", icon)
                put("width_px", c.widthPx.coerceIn(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX))
                put("zoom_percent", c.zoomPercent.coerceIn(ZOOM_MIN, ZOOM_MAX))
                put("auto_refresh_secs", c.autoRefreshSecs)
                put("notify", c.notify)
                if (c.saveLiked) put("save_liked", true)
                if (!next.hasOnlyTheDefaultSet) put("set", set)
            }
            next.copy(kept = next.kept.copy(columns = next.kept.columns + KeptItem(i, json)))
        }
    }
    val settings = file.settings.run { settings.copy(filenameTemplate = settleTemplate(filenameTemplate), suspendAfterSecs = suspendAfterSecs, discardAfterSecs = discardAfterSecs, theme = theme, quietHours = quietHours ?: settings.quietHours, language = language ?: settings.language) }
    return next.copy(settings = settings.checked()).checked()
}

/** この版の知らないサイトのプロファイルを足す。ID は `profileSeq` の番号になる */
private fun Workspace.keepProfile(site: String, name: String): Workspace {
    val seq = lastProfileNumber + 1
    val json = buildJsonObject {
        put("id", "p$seq")
        put("name", name)
        put("site", site)
    }
    return copy(profileSeq = seq, kept = kept.copy(profiles = kept.profiles + KeptItem(profiles.size + kept.profiles.size, json)))
}

/** 読めなかった設定ファイルの代わりに、空で始める。同じ番号を使い直すと、残っているログイン情報が別のプロファイルのものになる */
fun emptyWorkspaceAfter(unreadable: String): Workspace {
    val ids = Regex("\"p([0-9]+)\"|\"profile_seq\"\\s*:\\s*([0-9]+)").findAll(unreadable).map { it.groupValues[1] + it.groupValues[2] }
    // 壊れた大きな番号で、次の番号があふれないようにする
    return Workspace(profileSeq = ids.mapNotNull { it.toIntOrNull() }.filter { it < 1_000_000_000 }.maxOrNull() ?: 0)
}

/** 使ったことのあるプロファイルの番号のうち、最大のもの */
private val Workspace.lastProfileNumber: Int
    get() = maxOf(profileSeq, nextNumber(profiles.map { it.id } + kept.profiles.map { it.text("id") }, "p") - 1)

private val Workspace.columnIds: List<String> get() = columns.map { it.id } + kept.columns.map { it.text("id") }

private fun Settings.checked(): Settings {
    try {
        validateTemplate(filenameTemplate)
    } catch (e: TemplateException) {
        fail(tr("ファイル名の形式が不正です：${e.message}", "Invalid file name format: ${e.message}"))
    }
    if (suspendAfterSecs < 1 || discardAfterSecs < suspendAfterSecs) fail(tr("休止と破棄の時間が不正です", "Invalid pause or unload time"))
    if (quietHours.startMins !in 0..<24 * 60 || quietHours.endMins !in 0..<24 * 60) fail(tr("通知を止める時間帯が不正です", "Invalid quiet hours"))
    return this
}

/** 読み込んだものの矛盾を調べる。合わなければ例外 */
fun Workspace.checked(): Workspace {
    val sets = sets.ifEmpty { listOf(ColumnSet()) }
    val setIds = sets.map { it.id }.toSet()
    if (setIds.size != sets.size) fail(tr("セット ID が重複しています", "Duplicate set ID"))
    val current = currentSet.takeIf { it in setIds } ?: sets[0].id
    val profileIds = profiles.map { it.id }
    if (profileIds.distinct().size != profileIds.size) fail(tr("プロファイル ID が重複しています", "Duplicate profile ID"))
    if (kept.profiles.any { it.text("id").isEmpty() || it.text("id") in profileIds }) fail(tr("プロファイル ID が重複しています", "Duplicate profile ID"))
    if (columns.distinctBy { it.id }.size != columns.size) fail(tr("カラム ID が重複しています", "Duplicate column ID"))
    if (kept.columns.any { k -> k.text("id").isEmpty() || columns.any { it.id == k.text("id") } }) fail(tr("カラム ID が重複しています", "Duplicate column ID"))
    for (c in kept.columns) if (kept.profiles.none { it.text("id") == c.text("profile") && it.text("site") == c.text("site") }) fail(tr("カラムとプロファイルが一致しません", "A column doesn’t match its profile"))
    for (c in columns) if (profileOf(c)?.site != c.site) fail(tr("カラムとプロファイルが一致しません", "A column doesn’t match its profile"))
    for (c in columns) if ((c.home == null) == (c.site.home == null)) fail(tr("カラムのサイトと最初の URL が一致しません", "A column’s site doesn’t match its first URL"))
    return copy(
        sets = sets,
        currentSet = current,
        columns = columns.map {
            it.copy(
                // どのセットのものか分からないカラムは、今のセットに入れる。セットを知らない版で足したものと、
                // セットを使っていないときのもの。消えたように見えないように、開いてすぐ見えるところに置く
                set = it.set.takeIf(setIds::contains) ?: current,
                // 知らないサイトだった版で読み込んだカラムは、最初の URL が分からないので空にしてある
                url = it.url.ifEmpty { it.homeUrl },
                icon = it.icon?.takeIf(::isIcon),
                widthPx = it.widthPx.coerceIn(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX),
                zoomPercent = it.zoomPercent.coerceIn(ZOOM_MIN, ZOOM_MAX),
            )
        },
        profileSeq = lastProfileNumber,
    ).withDefaultSetNamed()
}

/** セットを使っていないときのセットの名前を、設定の言語に合わせる */
fun Workspace.withDefaultSetNamed(): Workspace =
    if (hasOnlyTheDefaultSet) copy(sets = listOf(sets[0].copy(name = defaultSetName(Langs.resolve(settings.language))))) else this

/** 最初に開くページにする URL。そのサイトのページだけを受け取り、追跡用のパラメータは落とす。決まりは `apply.rs` と同じ */
internal fun startPage(site: SiteId, url: String): String {
    val found = if (site == SiteId.Web) {
        when (val a = WebAddress.parse(url)) {
            is WebAddress.Web -> a.url
            is WebAddress.Supported -> a.link.url
            WebAddress.Invalid -> null
        }
    } else {
        PostLink.normalize(url)?.takeIf { it.site == site }?.url
    }
    return found ?: fail(tr("このページは、最初に開くページにできません", "This page can’t be used as the start page"))
}

/** 最初に開くページを選んであるカラムを、そのページに戻す。起動したときに呼ぶ */
fun Workspace.atStartPages(): Workspace = copy(columns = columns.map { it.copy(url = it.startUrl ?: it.url) })

private fun fail(message: String): Nothing = throw WorkspaceException(message)

private fun Workspace.add(site: SiteId, profile: String, url: String, home: String?, set: String?): Workspace {
    if (profile(profile).site != site) fail(tr("プロファイルのサイトとカラムのサイトが違います", "The profile and the column are for different sites"))
    return copy(columns = columns + Column("c${nextNumber(columnIds, "c")}", site, profile, url, home = home, set = set?.let { set(it).id } ?: currentSet))
}

private fun Workspace.copyColumn(c: Column, set: String) = copy(columns = columns + c.copy(id = "c${nextNumber(columnIds, "c")}", set = set))

private fun Workspace.column(id: String) = columns.find { it.id == id } ?: fail(tr("カラムが見つかりません", "Column not found"))

private fun Workspace.set(id: String) = sets.find { it.id == id } ?: fail(tr("セットが見つかりません", "Set not found"))

private fun Workspace.profile(id: String) = profiles.find { it.id == id } ?: fail(tr("プロファイルが見つかりません", "Profile not found"))

private fun Workspace.update(id: String, f: (Column) -> Column): Workspace {
    column(id)
    return copy(columns = columns.map { if (it.id == id) f(it) else it })
}

private val BAD_PROFILE_NAME get() = tr("プロファイル名が空か長すぎます", "The profile name is empty or too long")

/** 前後の空白を落とした名前。空か長すぎれば null */
internal fun trimmedName(raw: String): String? = raw.trim().takeIf { it.isNotEmpty() && it.codePointCount(0, it.length) <= MAX_NAME }

private fun Workspace.checkedSetName(raw: String, except: String?): String {
    val name = trimmedName(raw) ?: fail(tr("セット名が空か長すぎます", "The set name is empty or too long"))
    if (sets.any { it.id != except && it.name.equals(name, ignoreCase = true) }) fail(tr("同じ名前のセットがあります", "A set with this name already exists"))
    return name
}

private fun Workspace.checkedName(site: SiteId, raw: String, except: String?): String {
    val name = trimmedName(raw) ?: fail(BAD_PROFILE_NAME)
    // 比べ方は Windows 版と同じにする。違うと、同期で同じ名前かどうかが食い違う
    if (profiles.any { it.site == site && it.id != except && it.name.lowercase() == name.lowercase() }) fail(tr("同じ名前のプロファイルがあります", "A profile with this name already exists"))
    return name
}

/** まだ使っていない「セット n」 */
fun Workspace.freeSetName(): String = generateSequence(sets.size + 1) { it + 1 }.map { tr("セット $it", "Set $it") }.first { name -> sets.none { it.name.equals(name, ignoreCase = true) } }

/** 同じサイトのプロファイルと重ならない名前。重なるときは番号を付ける */
fun Workspace.freeName(site: SiteId, base: String): String =
    generateSequence(1) { it + 1 }.map { base.take(MAX_NAME - 4) + if (it == 1) "" else " $it" }
        .first { name -> profiles.none { it.site == site && it.name.equals(name, ignoreCase = true) } }

private fun nextNumber(ids: List<String>, prefix: String): Int =
    (ids.mapNotNull { it.removePrefix(prefix).toIntOrNull() }.maxOrNull() ?: 0) + 1
