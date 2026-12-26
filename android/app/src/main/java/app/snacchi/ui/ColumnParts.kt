package app.snacchi.ui

import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import app.snacchi.AppState
import app.snacchi.site.ColumnHost
import app.snacchi.site.PostLink
import app.snacchi.site.isLoginPage
import app.snacchi.site.outsideHost
import app.snacchi.workspace.Column
import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.ZOOM_DEFAULT
import app.snacchi.workspace.ZOOM_MAX
import app.snacchi.workspace.ZOOM_MIN
import kotlinx.coroutines.delay

@Composable
fun SiteMark(column: Column, size: Dp, modifier: Modifier = Modifier, unread: Boolean = false) =
    SiteMark(column.site, size, modifier, unread, column.home?.let(::hostInitial) ?: column.site.mono)

/** URL を指定したカラムは、どれも同じマークにならないように、ホストの頭文字を出す */
private fun hostInitial(url: String): String = url.substringAfter("://").removePrefix("www.").take(1).uppercase()

/** サイトの丸いアイコン。新着があれば右上に点を付ける */
@Composable
fun SiteMark(site: SiteId, size: Dp, modifier: Modifier = Modifier, unread: Boolean = false, mono: String = site.mono) {
    val p = LocalPalette.current
    Box(modifier.size(size)) {
        Box(Modifier.fillMaxSize().clip(CircleShape).background(siteColor(site, LocalDark.current)), Alignment.Center) {
            Text(mono, color = if (site == SiteId.X) p.surface else androidx.compose.ui.graphics.Color.White, fontWeight = FontWeight.Bold, fontSize = (size.value * 0.42f).sp)
        }
        if (unread) Box(Modifier.align(Alignment.TopEnd).size(size * 0.36f).clip(CircleShape).background(p.surface).padding(2.dp).clip(CircleShape).background(p.accent))
    }
}

/** 横に払うと閉じる知らせ。`notice` が別のものに変わったら、位置を戻す。横並びのカラムのスクロールには渡さない */
@Composable
fun SwipeAway(notice: Any, onDismiss: () -> Unit, modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) =
    key(notice) { SwipeToDismissBox(rememberSwipeToDismissBoxState(), backgroundContent = {}, modifier, onDismiss = { onDismiss() }, content = content) }

/** 保存の進行状況と、結果や失敗の知らせ。サイトの上に少しだけ重ねる */
@Composable
fun NoticeBar(host: ColumnHost, modifier: Modifier = Modifier) {
    val p = LocalPalette.current
    val notice = host.state.notice
    val progress = host.state.progress
    LaunchedEffect(notice) {
        if (notice != null && !notice.failed) {
            delay(3000)
            host.state.notice = null
        }
    }
    if (progress != null) {
        Column(modifier.fillMaxWidth().background(p.surface)) {
            Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(12.dp)) {
                Text(progress.fileName, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 13.sp)
                Text(progress.total?.let { "${mb(progress.received)} / ${mb(it)} MB" } ?: "${mb(progress.received)} MB", fontSize = 13.sp, color = p.textMuted)
            }
            val total = progress.total
            if (total != null && total > 0) {
                LinearProgressIndicator({ (progress.received.toFloat() / total).coerceIn(0f, 1f) }, Modifier.fillMaxWidth())
            } else {
                LinearProgressIndicator(Modifier.fillMaxWidth())
            }
        }
    } else if (notice != null) {
        SwipeAway(notice, { host.state.notice = null }, modifier) { Row(
            Modifier.fillMaxWidth().background(if (notice.failed) p.surface else p.successBg).padding(start = 16.dp, end = 4.dp)
                .heightIn(min = 44.dp).semantics { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
        ) {
            val tint = if (notice.failed) p.danger else p.text
            GlyphIcon(if (notice.failed) Glyph.Warn else Glyph.Check, null, Modifier.size(18.dp), tint)
            Text(notice.message, Modifier.weight(1f).padding(vertical = 8.dp), color = tint, fontSize = 13.sp)
            if (notice.failed) IconButton({ host.state.notice = null }) { GlyphIcon(Glyph.Close, "閉じる", Modifier.size(18.dp)) }
        } }
    }
}

/**
 * ヘッダーの名前。サイトの外にいる間だけ、いまのホストを下に添える（偽のログイン画面に気づけるように）。
 * 入りきらないときは前を省く。本当の持ち主は、ホスト名の終わりで分かる
 */
@Composable
fun HeaderName(name: String, host: ColumnHost, modifier: Modifier) {
    val out = outsideHost(host.column.site, host.state.url)
        ?: return Text(name, modifier, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    Column(modifier) {
        Text(name, fontWeight = FontWeight.Bold, fontSize = 14.sp, lineHeight = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(out, color = LocalPalette.current.textMuted, fontSize = 12.sp, lineHeight = 16.sp, maxLines = 1, overflow = TextOverflow.StartEllipsis)
    }
}

private fun mb(bytes: Long) = "%.1f".format(bytes / 1_000_000.0)

/** カラムの中身。WebView の持ち主は `ColumnHost` で、ここは置き場所を貸すだけ */
@Composable
fun SiteBody(host: ColumnHost, visible: Boolean, modifier: Modifier = Modifier) {
    val generation = host.state.generation
    // 隠れているカラムも重ねて置いてある（止めずに動かすため）。背景を塗ると、手前のカラムを覆ってしまう
    Box(if (visible) modifier.background(LocalPalette.current.surface) else modifier) {
        key(generation) {
            AndroidView(
                factory = { ctx ->
                    FrameLayout(ctx).also { slot ->
                        host.web?.let { w ->
                            (w.parent as? ViewGroup)?.removeView(w)
                            host.attach(ctx)
                            slot.addView(w, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                        }
                    }
                },
                modifier = Modifier.fillMaxSize(),
                onRelease = { it.removeAllViews() },
            ) { it.visibility = if (visible) android.view.View.VISIBLE else android.view.View.INVISIBLE }
        }
        if (!visible) return@Box
        // WebView が出すエラーのページを隠す
        if (host.state.reconnecting) {
            Box(Modifier.fillMaxSize().background(LocalPalette.current.surface).semantics { liveRegion = LiveRegionMode.Polite }, Alignment.Center) {
                Text("再接続しています…", color = LocalPalette.current.textMuted, fontSize = 13.sp)
            }
        }
        if (host.state.loading || host.state.reconnecting) LinearProgressIndicator(Modifier.fillMaxWidth().height(2.dp))
        host.state.error?.let { error ->
            Column(Modifier.fillMaxSize().background(LocalPalette.current.surface).padding(24.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                GlyphIcon(Glyph.Warn, null, Modifier.size(32.dp), LocalPalette.current.textMuted)
                Text("読み込めませんでした", fontWeight = FontWeight.Bold)
                Text(error, color = LocalPalette.current.textMuted, fontSize = 13.sp, textAlign = TextAlign.Center)
                OutlinedButton({ host.reload() }) { Text("再試行") }
            }
        }
    }
}

private val REFRESH = listOf(null to "しない", 60 to "1 分", 300 to "5 分", 900 to "15 分")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RefreshChoices(column: Column, onPick: (Int?) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        REFRESH.forEach { (secs, label) ->
            FilterChip(column.autoRefreshSecs == secs, { onPick(secs) }, { Text(label) })
        }
    }
}

/** X のカラムをたくさん更新しているときの注意。選ぶのは止めない */
@Composable
fun RefreshWarning() {
    Row(Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp)) {
        GlyphIcon(Glyph.Warn, null, Modifier.size(16.dp), LocalPalette.current.textMuted)
        Text("X のカラムを短い間隔でたくさん更新すると、アカウントが制限や凍結を受けることがあります。", fontSize = 13.sp)
    }
}

@Composable
fun NotifySwitch(column: Column, onChange: (Boolean) -> Unit) {
    if (column.site == SiteId.Web) return
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text(column.site.unavailableNotify ?: "新着を通知する", color = if (column.canNotify) LocalPalette.current.text else LocalPalette.current.textMuted)
        Switch(column.notify && column.canNotify, onChange, enabled = column.canNotify)
    }
}

private const val ZOOM_STEP = 10

@Composable
fun ZoomRow(column: Column, onChange: (Int) -> Unit) {
    val z = column.zoomPercent
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text("拡大率", Modifier.weight(1f))
        TextButton({ onChange(z - ZOOM_STEP) }, Modifier.semantics { contentDescription = "縮小" }, enabled = z > ZOOM_MIN) { Text("−", fontSize = 20.sp) }
        TextButton({ onChange(ZOOM_DEFAULT) }, Modifier.semantics { contentDescription = "拡大率 $z%。押すと 100% に戻す" }) { Text("$z%") }
        TextButton({ onChange(z + ZOOM_STEP) }, Modifier.semantics { contentDescription = "拡大" }, enabled = z < ZOOM_MAX) { Text("＋", fontSize = 20.sp) }
    }
}

private fun shortUrl(url: String) = url.removePrefix("https://").removeSuffix("/")

/** ホームの上のタブ（おすすめ、固定したリストなど）を変えても URL が変わらないサイトで、ホームにいるときの説明 */
private fun startPageHint(site: SiteId, url: String): String? {
    val page = shortUrl(url.substringBefore('?').substringBefore('#'))
    return when {
        site == SiteId.X && page in setOf("x.com", "x.com/home") -> "ホーム上部で選んだタブは記憶できません。リストは、X のメニューの「リスト」から開いてください"
        site == SiteId.Bluesky && page == "bsky.app" -> "ホーム上部で選んだタブは記憶できません。フィードやリストは、それぞれのページを開いてください"
        else -> null
    }
}

/** 起動したときと「ホーム」で開くページを選ぶ。`url` はいまのページ。ログインの途中のページは選べない */
@Composable
private fun StartPageChoice(column: Column, url: String, onPick: (String?) -> Unit) {
    val start = column.startUrl
    Text("最初に開くページ", color = LocalPalette.current.textMuted, fontSize = 13.sp)
    if (start != null) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(shortUrl(start), Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            TextButton({ onPick(null) }, Modifier.semantics { contentDescription = "最初に開くページの指定を解除" }) { Text("解除") }
        }
    }
    if (start == null || shortUrl(start) != shortUrl(url)) {
        TextButton({ onPick(url) }, enabled = PostLink.normalize(url)?.let(::isLoginPage) != true) { Text("このページを最初に開く") }
    }
    startPageHint(column.site, url)?.let { Text(it, color = LocalPalette.current.textMuted, fontSize = 13.sp) }
}

/** 「…」のメニュー。戻る・進む・再読み込み、自動更新、並べ替え、カラムの追加と設定 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ColumnMenu(app: AppState, column: Column, name: String, onClose: () -> Unit, onAdd: () -> Unit, onSettings: () -> Unit) {
    val host = app.host(column)
    val index = app.workspace.shown.indexOfFirst { it.id == column.id }
    val last = app.workspace.shown.lastIndex
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                SiteMark(column, 36.dp)
                Column(Modifier.weight(1f)) {
                    Text(name, fontWeight = FontWeight.Bold)
                    Text(shortUrl(host.state.url), color = LocalPalette.current.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                IconButton({ host.back() }, enabled = host.state.canGoBack) { GlyphIcon(Glyph.Back, "戻る", tint = LocalContentColor.current) }
                IconButton({ host.forward() }, enabled = host.state.canGoForward) { GlyphIcon(Glyph.Forward, "進む", tint = LocalContentColor.current) }
                IconButton({ host.reload(); onClose() }) { GlyphIcon(Glyph.Reload, "再読み込み") }
                TextButton({ host.navigate(column.homeUrl); onClose() }) { Text("ホーム") }
            }
            HorizontalDivider()
            Text("自動更新", color = LocalPalette.current.textMuted, fontSize = 13.sp)
            RefreshChoices(column) { app.dispatch(Command.SetAutoRefresh(column.id, it)) }
            if (column.refreshesXOften(app.workspace.columns)) RefreshWarning()
            NotifySwitch(column) { app.dispatch(Command.SetNotify(column.id, it)) }
            ZoomRow(column) { app.dispatch(Command.SetColumnZoom(column.id, it)) }
            HorizontalDivider()
            StartPageChoice(column, host.state.url) { app.dispatch(Command.SetStartPage(column.id, it)) }
            HorizontalDivider()
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton({ app.dispatch(Command.MoveColumn(column.id, index - 1)) }, enabled = index > 0) { Text("左へ移動") }
                TextButton({ app.dispatch(Command.MoveColumn(column.id, index + 1)) }, enabled = index < last) { Text("右へ移動") }
                Spacer(Modifier.weight(1f))
                TextButton({ onClose(); app.dispatch(Command.RemoveColumn(column.id)) }) { Text("閉じる", color = LocalPalette.current.danger) }
            }
            val others = app.workspace.sets.filter { it.id != column.set }
            if (others.isNotEmpty()) {
                HorizontalDivider()
                Text("ほかのセット", color = LocalPalette.current.textMuted, fontSize = 13.sp)
                others.forEach { s ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(s.name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        TextButton({ onClose(); app.moveToSet(column, s) }, Modifier.semantics { contentDescription = "${s.name} に移動" }) { Text("移動") }
                        TextButton({ onClose(); app.copyToSet(column, s) }, Modifier.semantics { contentDescription = "${s.name} にコピー" }) { Text("コピー") }
                    }
                }
            }
            HorizontalDivider()
            TextButton({ onClose(); app.openCopied() }, Modifier.fillMaxWidth()) {
                GlyphIcon(Glyph.Paste, null, Modifier.size(18.dp), LocalContentColor.current)
                Text("コピーした URL を開く", Modifier.padding(start = 8.dp))
            }
            UpdateItem(app, onPressed = onClose)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                Button({ onClose(); onAdd() }, Modifier.weight(1f)) { Text("カラムを追加") }
                OutlinedButton({ onClose(); onSettings() }, Modifier.weight(1f)) { Text("設定") }
            }
        }
    }
}
