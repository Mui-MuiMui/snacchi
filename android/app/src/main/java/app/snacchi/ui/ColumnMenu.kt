package app.snacchi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.site.ColumnHost
import app.snacchi.site.HomeList
import app.snacchi.site.PostLink
import app.snacchi.site.isLoginPage
import app.snacchi.tr
import app.snacchi.workspace.Column
import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.ZOOM_DEFAULT
import app.snacchi.workspace.ZOOM_MAX
import app.snacchi.workspace.ZOOM_MIN

/** メニューの 1 行。文字が大きい設定などで `controls` が右に入らなければ、下の行に回る */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MenuRow(glyph: Glyph, label: String, modifier: Modifier = Modifier, note: String? = null, enabled: Boolean = true, controls: @Composable RowScope.() -> Unit = {}) {
    val p = LocalPalette.current
    Row(modifier.fillMaxWidth().heightIn(min = 52.dp).padding(horizontal = 14.dp, vertical = 2.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        GlyphIcon(glyph, null, Modifier.size(20.dp), if (enabled) p.accent else p.textMuted)
        FlowRow(Modifier.weight(1f), Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.padding(end = 8.dp)) {
                Text(label, color = if (enabled) p.text else p.textMuted, fontSize = 15.sp, lineHeight = 20.sp)
                if (note != null) Text(note, color = p.textMuted, fontSize = 12.sp, lineHeight = 17.sp)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically, content = controls)
        }
    }
}

@Composable
private fun RowButton(label: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) =
    SoftButton(onClick, modifier, enabled, contentPadding = PaddingValues(horizontal = 13.dp)) { Text(label, fontSize = 13.sp) }

/** 1 つだけ選ぶ、つながったボタン */
@Composable
private fun <T> Segments(items: List<Pair<T, String>>, current: T, onPick: (T) -> Unit) {
    val p = LocalPalette.current
    val shape = RoundedCornerShape(10.dp)
    Row(Modifier.height(IntrinsicSize.Min).clip(shape).border(1.dp, p.borderStrong, shape).background(p.surface)) {
        items.forEachIndexed { i, (value, label) ->
            val on = value == current
            if (i > 0) VerticalDivider()
            Box(Modifier.background(if (on) p.accent else p.surface).selectable(on, role = Role.RadioButton) { onPick(value) }.heightIn(min = TOUCH).padding(horizontal = 9.dp), Alignment.Center) {
                Text(label, color = if (on) p.surface else p.text, fontSize = 13.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun RowScope.PageButton(glyph: Glyph, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    val p = LocalPalette.current
    Box(Modifier.weight(1f).alpha(if (enabled) 1f else 0.4f).clip(RoundedCornerShape(14.dp)).background(p.accentSoft).clickable(enabled, role = Role.Button, onClick = onClick).heightIn(min = TOUCH), Alignment.Center) {
        GlyphIcon(glyph, label, Modifier.size(20.dp), p.onAccentSoft)
    }
}

@Composable
private fun RowScope.ActionTile(action: MainAction, onClick: () -> Unit) =
    Column(
        Modifier.weight(1f).fillMaxHeight().clip(RoundedCornerShape(14.dp)).background(action.background).clickable(role = Role.Button, onClick = onClick).padding(horizontal = 4.dp, vertical = 10.dp),
        Arrangement.spacedBy(5.dp), Alignment.CenterHorizontally,
    ) {
        GlyphIcon(action.glyph, null, Modifier.size(24.dp), action.color)
        Text(action.label, color = action.color, fontSize = 12.sp, lineHeight = 15.sp, letterSpacing = 0.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    }

@Composable
private fun Tiles(content: @Composable RowScope.() -> Unit) = Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), Arrangement.spacedBy(8.dp), content = content)

/** ホームの上のタブ（おすすめ、固定したリストなど）を変えても URL が変わらないサイトで、ホームにいるときの説明 */
private fun startPageHint(site: SiteId, url: String): String? {
    val page = shortUrl(url.substringBefore('?').substringBefore('#'))
    return when {
        site == SiteId.X && page in setOf("x.com", "x.com/home") -> tr("上のタブでリストを選んでからこのメニューを開くと、そのリストを指定できます", "To start on a list, pick it in the tabs at the top, then open this menu.")
        site == SiteId.Bluesky && page == "bsky.app" -> tr("ホーム上部で選んだタブは記憶できません。フィードやリストは、それぞれのページを開いてください", "The tab you pick at the top of Home can’t be remembered. To start on a feed or list, open its own page.")
        site == SiteId.MisskeyIo && page in setOf("misskey.io", "misskey.io/timeline") -> tr("上のタブは、再読み込みすると、同じアカウントのほかのカラムで選んだタブに変わることがあります。リストやアンテナは、それぞれのページを開いてください", "After a reload, the tab at the top can switch to the one you last picked in another column with the same account. To start on a list or antenna, open its own page.")
        else -> null
    }
}

private const val ZOOM_STEP = 10

@Composable
private fun ZoomRow(column: Column, onChange: (Int) -> Unit) {
    val z = column.zoomPercent
    MenuRow(Glyph.Zoom, tr("拡大率", "Zoom")) {
        RowButton("−", { onChange(z - ZOOM_STEP) }, Modifier.semantics { contentDescription = tr("縮小", "Zoom out") }, z > ZOOM_MIN)
        TextButton({ onChange(ZOOM_DEFAULT) }, Modifier.semantics { contentDescription = tr("拡大率 $z%。押すと 100% に戻す", "Zoom $z%. Reset to 100%") }, contentPadding = PaddingValues(horizontal = 4.dp)) { Text("$z%") }
        RowButton("＋", { onChange(z + ZOOM_STEP) }, Modifier.semantics { contentDescription = tr("拡大", "Zoom in") }, z < ZOOM_MAX)
    }
}

/** 起動したときと「ホーム」で開くページを選ぶ。`url` はいまのページ。ログインの途中のページは選べない */
@Composable
private fun StartPageChoice(column: Column, url: String, homeList: HomeList?, onPick: (String?) -> Unit) {
    val start = column.startUrl
    val hint = startPageHint(column.site, url)
    val list = homeList.takeIf { hint != null }
    if (start != null) {
        MenuRow(Glyph.Flag, tr("最初に開くページ", "Start page"), note = shortUrl(start)) {
            RowButton(tr("解除", "Clear"), { onPick(null) }, Modifier.semantics { contentDescription = tr("最初に開くページの指定を解除", "Clear start page") })
        }
    }
    val note = when {
        list == null -> hint
        list.url == null -> tr("このリストはまだ指定できません。再読み込みして、タブを選び直してください", "This list can’t be set yet. Reload, then pick its tab again.")
        else -> null
    }
    val pickList = list != null && (list.url == null || list.url != start)
    val pickPage = list == null && (start == null || shortUrl(start) != shortUrl(url))
    if (start != null && (pickList || pickPage)) MenuLine()
    when {
        pickList -> PickRow(tr("表示中のリストを最初に開く", "Set this list as start page"), note, list.url != null) { onPick(list.url) }
        pickPage ->
            PickRow(if (hint != null) tr("ホームを最初に開く", "Set Home as start page") else tr("このページを最初に開く", "Set as start page"), note, PostLink.normalize(url)?.let(::isLoginPage) != true) { onPick(url) }
        note != null -> Text(note, Modifier.padding(start = 46.dp, end = 14.dp, bottom = 10.dp), color = LocalPalette.current.textMuted, fontSize = 12.sp, lineHeight = 17.sp)
    }
}

@Composable
private fun PickRow(label: String, note: String?, enabled: Boolean, onClick: () -> Unit) =
    Row(Modifier.clickable(enabled, role = Role.Button, onClick = onClick).padding(end = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        MenuRow(Glyph.Flag, label, Modifier.weight(1f).padding(vertical = 4.dp), note, enabled)
        GlyphIcon(Glyph.Forward, null, Modifier.size(16.dp), LocalPalette.current.textMuted)
    }

/** サイトのマークの代わりに出すアイコン。画像を選ぶか、いまのページのファビコンにする */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun IconChoice(app: AppState, column: Column, host: ColumnHost, onClose: () -> Unit) {
    // `web` は画面が見る値ではないので、作り直しのたびに増える `generation` も読む
    val page = host.state.generation >= 0 && host.web != null && host.state.error == null && !host.state.reconnecting
    MenuRow(Glyph.Image, tr("アイコン", "Icon")) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            // 失敗の知らせはメニューの後ろに出るので、閉じてから始める
            RowButton(tr("画像を選ぶ", "Choose image"), { onClose(); app.pickIcon(column) })
            RowButton(tr("ファビコン", "Site favicon"), { onClose(); app.setIconFromSite(column) }, enabled = page)
            if (column.icon != null) RowButton(tr("元に戻す", "Reset"), { app.resetIcon(column) })
        }
    }
}

@Composable
private fun MenuLine() = HorizontalDivider(Modifier.padding(horizontal = 14.dp))

/** 「…」のメニュー。上から、ページの移動、アプリ全体の操作、このカラムの設定、カラムを閉じる */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ColumnMenu(app: AppState, column: Column, name: String, onClose: () -> Unit, onAdd: () -> Unit, onSettings: () -> Unit) {
    val p = LocalPalette.current
    val host = app.host(column)
    val index = app.workspace.shown.indexOfFirst { it.id == column.id }
    val last = app.workspace.shown.lastIndex
    LaunchedEffect(host) { host.findHomeList() }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 16.dp), Arrangement.spacedBy(10.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                SiteMark(column, 36.dp)
                Column(Modifier.weight(1f)) {
                    Text(name, fontWeight = FontWeight.Bold, lineHeight = 22.sp)
                    Text(shortUrl(host.state.url), color = p.textMuted, fontSize = 13.sp, lineHeight = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            Tiles {
                PageButton(Glyph.Back, tr("戻る", "Back"), host.state.canGoBack) { host.back() }
                PageButton(Glyph.Forward, tr("進む", "Forward"), host.state.canGoForward) { host.forward() }
                PageButton(Glyph.Reload, tr("再読み込み", "Reload")) { host.reload(); onClose() }
                PageButton(Glyph.Home, tr("ホーム", "Home")) { host.navigate(column.homeUrl); onClose() }
            }
            UpdateItem(app, onPressed = onClose)
            Tiles {
                if (app.searchable.isNotEmpty()) ActionTile(MainAction.Search) { onClose(); app.searchOpen = true }
                ActionTile(MainAction.OpenCopied) { onClose(); app.openCopied() }
                ActionTile(MainAction.ReadLater) { onClose(); app.openReadLater() }
                ActionTile(MainAction.Settings) { onClose(); onSettings() }
            }
            Button({ onClose(); onAdd() }, Modifier.fillMaxWidth().heightIn(min = 48.dp)) { GlyphLabel(Glyph.Plus, tr("カラムを追加", "Add column")) }
            Column(Modifier.clip(RoundedCornerShape(14.dp)).background(p.chip)) {
                MenuRow(Glyph.Clock, tr("自動更新", "Auto-refresh")) { Segments(refreshOptions(), column.autoRefreshSecs) { app.dispatch(Command.SetAutoRefresh(column.id, it)) } }
                if (column.refreshesOften(app.workspace.columns)) Box(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 10.dp)) { RefreshWarning() }
                MenuLine()
                if (column.site != SiteId.Web) {
                    MenuRow(Glyph.Bell, notifyLabel(column), enabled = column.canNotify) {
                        Switch(column.notify && column.canNotify, { app.dispatch(Command.SetNotify(column.id, it)) }, enabled = column.canNotify)
                    }
                    MenuLine()
                }
                column.site.saveLikedLabel?.let { label ->
                    MenuRow(Glyph.Heart, label) { Switch(column.saveLiked, { app.dispatch(Command.SetSaveLiked(column.id, it)) }) }
                    MenuLine()
                }
                ZoomRow(column) { app.dispatch(Command.SetColumnZoom(column.id, it)) }
                MenuLine()
                StartPageChoice(column, host.state.url, host.state.homeList) { app.dispatch(Command.SetStartPage(column.id, it)) }
                MenuLine()
                IconChoice(app, column, host, onClose)
                if (last > 0) {
                    MenuLine()
                    MenuRow(Glyph.Swap, tr("カラムを移動", "Move column")) {
                        RowButton(tr("左へ", "Left"), { app.dispatch(Command.MoveColumn(column.id, index - 1)) }, enabled = index > 0)
                        RowButton(tr("右へ", "Right"), { app.dispatch(Command.MoveColumn(column.id, index + 1)) }, enabled = index < last)
                    }
                }
                app.workspace.sets.filter { it.id != column.set }.forEach { s ->
                    MenuLine()
                    MenuRow(Glyph.Layers, s.name, note = tr("ほかのセット", "Other sets")) {
                        RowButton(tr("移動", "Move"), { onClose(); app.moveToSet(column, s) }, Modifier.semantics { contentDescription = tr("${s.name} に移動", "Move to ${s.name}") })
                        RowButton(tr("コピー", "Copy"), { onClose(); app.copyToSet(column, s) }, Modifier.semantics { contentDescription = tr("${s.name} にコピー", "Copy to ${s.name}") })
                    }
                }
            }
            SoftButton({ onClose(); app.dispatch(Command.RemoveColumn(column.id)) }, Modifier.fillMaxWidth().heightIn(min = 48.dp), danger = true, glyph = Glyph.Close) { Text(tr("このカラムを閉じる", "Close column")) }
        }
    }
}
