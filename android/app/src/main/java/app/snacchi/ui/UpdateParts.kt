package app.snacchi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.tr
import app.snacchi.update.UpdateState

/** 押して更新を始められる版。無いときと更新中は null */
private val UpdateState.offered
    get() = when (this) {
        is UpdateState.Available -> version
        is UpdateState.Draft -> version
        is UpdateState.Failed -> version
        else -> null
    }

private val UpdateState.progress
    get() = when (this) {
        is UpdateState.Downloading -> percent
        is UpdateState.Installing -> 100
        else -> null
    }

val UpdateState.busy get() = progress != null

@Composable
fun UpdateItem(app: AppState, modifier: Modifier = Modifier, onPressed: () -> Unit = {}) {
    val version = app.updater.state.offered ?: return
    Button({ onPressed(); app.updater.start() }, modifier.fillMaxWidth()) { Text(tr("アプリを $version に更新", "Update to $version")) }
}

/** すぐに新しい版を確認する。見つかると、ここは消えて `UpdateItem` が出る */
@Composable
fun UpdateCheck(app: AppState) {
    if (app.updater.state != UpdateState.None) return
    var checking by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf<String?>(null) }
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        SoftButton({
            checking = true
            result = null
            app.updater.checkNow { checking = false; result = it }
        }, enabled = !checking) { Text(if (checking) tr("確認中…", "Checking…") else tr("更新を確認", "Check for updates")) }
        result?.let { Text(it, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, color = LocalPalette.current.textMuted, fontSize = 13.sp) }
    }
}

@Composable
fun UpdateProgress(app: AppState, modifier: Modifier = Modifier) {
    val percent = app.updater.state.progress ?: return
    Column(modifier.defaultMinSize(48.dp, 48.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        val color = LocalPalette.current.textMuted
        Text(tr("更新中", "Updating"), color = color, fontSize = 12.sp, lineHeight = 16.sp, softWrap = false)
        Text("$percent%", color = color, fontSize = 12.sp, lineHeight = 16.sp)
    }
}

/** 「あとで」のあとも見失わないように、更新の項目へたどるアイコンに点を付ける */
@Composable
fun UpdateDotIcon(app: AppState, glyph: Glyph, label: String, tint: Color = LocalPalette.current.text) {
    val offered = app.updater.state.offered != null
    Box {
        GlyphIcon(glyph, if (offered) tr("$label（アプリの更新あり）", "$label (update available)") else label, tint = tint)
        if (offered) Box(Modifier.align(Alignment.TopEnd).size(8.dp).clip(CircleShape).background(LocalPalette.current.accent))
    }
}

@Composable
fun UpdateDialogs(app: AppState, busy: Boolean) {
    val updater = app.updater
    when (val s = updater.state) {
        // ほかのものを開いているうちは、割り込まない
        is UpdateState.Available -> if (s.ask && !busy && app.pendingOpen == null && app.sheet == null && app.selecting == null && app.fullscreen == null) AlertDialog(
            { updater.dismiss() }, title = { Text(tr("新しいバージョン ${s.version}", "Version ${s.version} is available")) }, text = { Text(tr("更新すると、アプリが再起動します。", "The app will restart to finish updating.")) },
            confirmButton = { Button({ updater.start() }) { Text(tr("更新する", "Update")) } },
            dismissButton = { PlainButton({ updater.postpone() }) { Text(tr("あとで", "Later")) } },
        )
        is UpdateState.Draft -> AlertDialog(
            { updater.dismiss() }, title = { Text(tr("入力中の文章があります", "You have unsent text")) }, text = { Text(tr("更新すると消えます。", "Updating will discard it.")) },
            confirmButton = { Button({ updater.loseDrafts() }) { Text(tr("更新", "Update")) } },
            dismissButton = { PlainButton({ updater.dismiss() }) { Text(tr("キャンセル", "Cancel")) } },
        )
        is UpdateState.Failed -> AlertDialog(
            { updater.dismiss() }, title = { Text(tr("更新できませんでした", "Couldn’t update")) }, text = { Text(s.message) },
            confirmButton = { Button({ updater.start() }) { Text(tr("再試行", "Try again")) } },
            dismissButton = { PlainButton({ updater.dismiss() }) { Text(tr("閉じる", "Close")) } },
        )
        else -> Unit
    }
}
