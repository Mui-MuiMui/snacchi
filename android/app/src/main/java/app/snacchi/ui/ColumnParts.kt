package app.snacchi.ui

import android.graphics.BitmapFactory
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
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
import app.snacchi.site.HomeList
import app.snacchi.site.NOTICE_MS
import app.snacchi.site.PostLink
import app.snacchi.site.isLoginPage
import app.snacchi.site.outsideHost
import app.snacchi.tr
import app.snacchi.workspace.Column
import app.snacchi.workspace.Command
import app.snacchi.workspace.SharedProfile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.ZOOM_DEFAULT
import app.snacchi.workspace.ZOOM_MAX
import app.snacchi.workspace.ZOOM_MIN
import kotlin.io.encoding.Base64
import kotlinx.coroutines.delay

@Composable
fun SiteMark(column: Column, size: Dp, modifier: Modifier = Modifier, unread: Boolean = false) = SiteMark(column.site, column.icon, column.home, size, modifier, unread)

/** プロファイルのアイコン。カラムで選んだものと同じ */
@Composable
fun SiteMark(profile: SharedProfile, size: Dp) = SiteMark(profile.site, profile.icon, profile.url, size)

/** `chosen` は利用者が選んだアイコン。なければ、サイトのマークを出す */
@Composable
private fun SiteMark(site: SiteId, chosen: String?, home: String?, size: Dp, modifier: Modifier = Modifier, unread: Boolean = false) {
    val icon = remember(chosen) { chosen?.let(::decodeIcon) } ?: return SiteMark(site, size, modifier, unread, home?.let(::hostInitial) ?: site.mono)
    Marked(size, modifier, unread) {
        // 暗い色の透けたファビコンが暗い画面で消えないように、どちらの画面でも下地は白
        Image(icon, null, Modifier.fillMaxSize().clip(RoundedCornerShape(percent = 22)).background(Color.White), filterQuality = FilterQuality.Medium)
    }
}

private fun decodeIcon(icon: String): ImageBitmap? = runCatching {
    val bytes = Base64.Default.decode(icon.substringAfter(','))
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
}.getOrNull()

/** URL を指定したカラムは、どれも同じマークにならないように、ホストの頭文字を出す */
private fun hostInitial(url: String): String = url.substringAfter("://").removePrefix("www.").take(1).uppercase()

/** サイトの丸いアイコン。新着があれば右上に点を付ける */
@Composable
fun SiteMark(site: SiteId, size: Dp, modifier: Modifier = Modifier, unread: Boolean = false, mono: String = site.mono) {
    val p = LocalPalette.current
    Marked(size, modifier, unread) {
        Box(Modifier.fillMaxSize().clip(CircleShape).background(siteColor(site, LocalDark.current)), Alignment.Center) {
            Text(mono, color = if (site == SiteId.X) p.surface else Color.White, fontWeight = FontWeight.Bold, fontSize = (size.value * 0.42f).sp)
        }
    }
}

@Composable
private fun Marked(size: Dp, modifier: Modifier, unread: Boolean, mark: @Composable () -> Unit) {
    val p = LocalPalette.current
    Box(modifier.size(size)) {
        mark()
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
            delay(NOTICE_MS)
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
            if (notice.failed) IconButton({ host.state.notice = null }) { GlyphIcon(Glyph.Close, tr("閉じる", "Close"), Modifier.size(18.dp)) }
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
                Text(tr("再接続しています…", "Reconnecting…"), color = LocalPalette.current.textMuted, fontSize = 13.sp)
            }
        }
        if (host.state.loading || host.state.reconnecting) LinearProgressIndicator(Modifier.fillMaxWidth().height(2.dp))
        host.state.error?.let { error ->
            Column(Modifier.fillMaxSize().background(LocalPalette.current.surface).padding(24.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                GlyphIcon(Glyph.Warn, null, Modifier.size(32.dp), LocalPalette.current.textMuted)
                Text(tr("読み込めませんでした", "Couldn’t load"), fontWeight = FontWeight.Bold)
                Text(error, color = LocalPalette.current.textMuted, fontSize = 13.sp, textAlign = TextAlign.Center)
                SoftButton({ host.reload() }, glyph = Glyph.Reload) { Text(tr("再試行", "Try again")) }
            }
        }
    }
}

internal fun refreshOptions() = listOf(null to tr("しない", "Off"), 60 to tr("1 分", "1 min"), 300 to tr("5 分", "5 min"), 900 to tr("15 分", "15 min"))

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RefreshChoices(column: Column, onPick: (Int?) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        refreshOptions().forEach { (secs, label) ->
            FilterChip(column.autoRefreshSecs == secs, { onPick(secs) }, { Text(label) })
        }
    }
}

/** カラムをたくさん更新しているときの注意。選ぶのは止めない */
@Composable
fun RefreshWarning() = Warning(tr("短い間隔でたくさんのカラムを更新すると、アカウントが制限や凍結を受けることがあります。", "Refreshing many columns at short intervals can get your account limited or suspended."))

@Composable
fun Warning(text: String) {
    Row(Modifier.semantics { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(8.dp)) {
        GlyphIcon(Glyph.Warn, null, Modifier.size(16.dp), LocalPalette.current.textMuted)
        Text(text, fontSize = 13.sp)
    }
}

internal fun notifyLabel(column: Column) = column.site.unavailableNotify ?: tr("新着を通知する", "Notify me")

@Composable
fun NotifySwitch(column: Column, onChange: (Boolean) -> Unit) {
    if (column.site == SiteId.Web) return
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text(notifyLabel(column), color = if (column.canNotify) LocalPalette.current.text else LocalPalette.current.textMuted)
        Switch(column.notify && column.canNotify, onChange, enabled = column.canNotify)
    }
}

internal fun shortUrl(url: String) = url.removePrefix("https://").removeSuffix("/")
