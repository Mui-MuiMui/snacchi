package app.snacchi.workspace

import app.snacchi.media.TemplateException
import app.snacchi.media.validateTemplate
import app.snacchi.site.WebAddress
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** ワークスペースを変える手段はこれだけ。形は Windows 版の `WorkspaceCommand` と同じ */
@Serializable
sealed interface Command {
    @Serializable @SerialName("add_column")
    data class AddColumn(val site: SiteId, val profile: String) : Command

    /** `SiteId.Web` のカラムを足す */
    @Serializable @SerialName("add_web_column")
    data class AddWebColumn(val url: String, val profile: String) : Command

    @Serializable @SerialName("remove_column")
    data class RemoveColumn(val id: String) : Command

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

    @Serializable @SerialName("create_profile")
    data class CreateProfile(val site: SiteId, val name: String) : Command

    @Serializable @SerialName("rename_profile")
    data class RenameProfile(val id: String, val name: String) : Command

    /** 使っているカラムも閉じ、ログイン情報も消す */
    @Serializable @SerialName("delete_profile")
    data class DeleteProfile(val id: String) : Command

    @Serializable @SerialName("update_settings")
    data class UpdateSettings(val settings: Settings) : Command

    /** カラムと設定を、書き出したファイルのものに入れ替える。プロファイルは消さない（ログイン情報を失わないため） */
    @Serializable @SerialName("import")
    data class Import(val file: SettingsFile) : Command
}

class WorkspaceException(message: String) : Exception(message)

private const val MAX_PROFILE_NAME = 64

/** 検査に通らなければ例外を投げ、ワークスペースは変わらない */
fun Workspace.apply(cmd: Command): Workspace = when (cmd) {
    is Command.AddColumn -> add(cmd.site, cmd.profile, cmd.site.home ?: fail("開けない URL です"), null)
    is Command.AddWebColumn -> {
        // 対応サイトの URL は、画面が先に見分けて、そのサイトのカラムとして足す
        val url = (WebAddress.parse(cmd.url) as? WebAddress.Web)?.url ?: fail("開けない URL です")
        add(SiteId.Web, cmd.profile, url, url)
    }
    is Command.RemoveColumn -> {
        column(cmd.id)
        copy(columns = columns.filter { it.id != cmd.id })
    }
    is Command.MoveColumn -> {
        val c = column(cmd.id)
        if (cmd.to !in columns.indices) fail("移動先が範囲外です")
        copy(columns = (columns - c).toMutableList().apply { add(cmd.to, c) })
    }
    is Command.SetColumnWidth -> update(cmd.id) { it.copy(widthPx = cmd.widthPx.coerceIn(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX)) }
    is Command.SetColumnZoom -> update(cmd.id) { it.copy(zoomPercent = cmd.percent.coerceIn(ZOOM_MIN, ZOOM_MAX)) }
    is Command.SetAutoRefresh -> {
        if (cmd.everySecs != null && cmd.everySecs < 1) fail("自動更新の間隔は 1 秒以上にしてください")
        update(cmd.id) { it.copy(autoRefreshSecs = cmd.everySecs) }
    }
    is Command.SetNotify -> update(cmd.id) { it.copy(notify = cmd.on) }
    is Command.CreateProfile -> {
        val name = checkedName(cmd.site, cmd.name, null)
        val seq = maxOf(profileSeq, nextNumber(profiles.map { it.id }, "p") - 1) + 1 // 消した番号は使い回さない
        copy(profiles = profiles + Profile("p$seq", name, cmd.site), profileSeq = seq)
    }
    is Command.RenameProfile -> {
        val p = profile(cmd.id)
        val name = checkedName(p.site, cmd.name, p.id)
        copy(profiles = profiles.map { if (it.id == p.id) it.copy(name = name) else it })
    }
    is Command.DeleteProfile -> {
        profile(cmd.id)
        copy(profiles = profiles.filter { it.id != cmd.id }, columns = columns.filter { it.profile != cmd.id })
    }
    is Command.UpdateSettings -> {
        copy(settings = cmd.settings.checked())
    }
    is Command.Import -> import(cmd.file)
}

private fun Workspace.import(file: SettingsFile): Workspace {
    if (file.profiles.distinctBy { it.id }.size != file.profiles.size) fail("プロファイル ID が重複しています")
    var next = this
    var listed = Workspace()
    // ファイルの中の ID → この端末のプロファイル。サイトと名前が同じなら、今のログインをそのまま使う
    val mine = file.profiles.associate { p ->
        val name = listed.checkedName(p.site, p.name, null)
        listed = listed.copy(profiles = listed.profiles + p.copy(name = name))
        val known = profiles.find { it.site == p.site && it.name.equals(name, ignoreCase = true) }
        if (known == null) next = next.apply(Command.CreateProfile(p.site, name))
        p.id to (known ?: next.profiles.last())
    }
    // 閉じるカラムの ID は使い回さない。WebView と通知が、前のカラムのものと混ざらないように
    val first = nextNumber(columns.map { it.id }, "c")
    val opened = file.columns.mapIndexed { i, c ->
        val profile = mine[c.profile] ?: fail("プロファイルが見つかりません")
        // 対応サイトが増えたあとに、前の版で書き出した URL のカラムも読めるように、対応サイトの URL も受け取る
        val home = c.home?.let {
            when (val a = WebAddress.parse(it)) {
                is WebAddress.Web -> a.url
                is WebAddress.Supported -> a.link.url
                WebAddress.Invalid -> fail("開けない URL です")
            }
        }
        if ((home == null) == (profile.site.home == null)) fail("カラムのサイトと最初の URL が合いません")
        if (c.autoRefreshSecs != null && c.autoRefreshSecs < 1) fail("自動更新の間隔は 1 秒以上にしてください")
        if (c.widthPx < 0 || c.zoomPercent < 0) fail("幅か拡大率が不正です")
        Column("c${first + i}", profile.site, profile.id, profile.site.home ?: home.orEmpty(), home, c.widthPx, c.zoomPercent, c.autoRefreshSecs, c.notify)
    }
    val settings = file.settings.run { settings.copy(filenameTemplate = filenameTemplate, suspendAfterSecs = suspendAfterSecs, discardAfterSecs = discardAfterSecs, theme = theme) }
    return next.copy(columns = opened, settings = settings.checked()).checked()
}

private fun Settings.checked(): Settings {
    try {
        validateTemplate(filenameTemplate)
    } catch (e: TemplateException) {
        fail("ファイル名の規則が不正です：${e.message}")
    }
    if (suspendAfterSecs < 1 || discardAfterSecs < suspendAfterSecs) fail("休止と破棄の時間が不正です")
    return this
}

/** 読み込んだものの矛盾を調べる。合わなければ例外 */
fun Workspace.checked(): Workspace {
    if (profiles.distinctBy { it.id }.size != profiles.size) fail("プロファイル ID が重複しています")
    if (columns.distinctBy { it.id }.size != columns.size) fail("カラム ID が重複しています")
    for (c in columns) if (profileOf(c)?.site != c.site) fail("カラムとプロファイルが合いません")
    for (c in columns) if ((c.home == null) == (c.site.home == null)) fail("カラムのサイトと最初の URL が合いません")
    return copy(
        columns = columns.map { it.copy(widthPx = it.widthPx.coerceIn(COLUMN_WIDTH_MIN, COLUMN_WIDTH_MAX), zoomPercent = it.zoomPercent.coerceIn(ZOOM_MIN, ZOOM_MAX)) },
        profileSeq = maxOf(profileSeq, nextNumber(profiles.map { it.id }, "p") - 1),
    )
}

private fun fail(message: String): Nothing = throw WorkspaceException(message)

private fun Workspace.add(site: SiteId, profile: String, url: String, home: String?): Workspace {
    if (profile(profile).site != site) fail("プロファイルのサイトとカラムのサイトが違います")
    return copy(columns = columns + Column("c${nextNumber(columns.map { it.id }, "c")}", site, profile, url, home))
}

private fun Workspace.column(id: String) = columns.find { it.id == id } ?: fail("カラムが見つかりません")

private fun Workspace.profile(id: String) = profiles.find { it.id == id } ?: fail("プロファイルが見つかりません")

private fun Workspace.update(id: String, f: (Column) -> Column): Workspace {
    column(id)
    return copy(columns = columns.map { if (it.id == id) f(it) else it })
}

private fun Workspace.checkedName(site: SiteId, raw: String, except: String?): String {
    val name = raw.trim()
    if (name.isEmpty() || name.codePointCount(0, name.length) > MAX_PROFILE_NAME) fail("プロファイル名が空か長すぎます")
    if (profiles.any { it.site == site && it.id != except && it.name.equals(name, ignoreCase = true) }) fail("同じ名前のプロファイルがあります")
    return name
}

/** 同じサイトのプロファイルと重ならない名前。重なるときは番号を付ける */
fun Workspace.freeName(site: SiteId, base: String): String =
    generateSequence(1) { it + 1 }.map { base.take(MAX_PROFILE_NAME - 4) + if (it == 1) "" else " $it" }
        .first { name -> profiles.none { it.site == site && it.name.equals(name, ignoreCase = true) } }

private fun nextNumber(ids: List<String>, prefix: String): Int =
    (ids.mapNotNull { it.removePrefix(prefix).toIntOrNull() }.maxOrNull() ?: 0) + 1
