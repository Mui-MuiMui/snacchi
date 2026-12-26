package app.snacchi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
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
    Button({ onPressed(); app.updater.start() }, modifier.fillMaxWidth()) { Text("アプリを $version に更新") }
}

@Composable
fun UpdateProgress(app: AppState, modifier: Modifier = Modifier) {
    val percent = app.updater.state.progress ?: return
    Column(modifier.defaultMinSize(48.dp, 48.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        val color = LocalPalette.current.textMuted
        Text("更新中", color = color, fontSize = 12.sp, lineHeight = 16.sp, softWrap = false)
        Text("$percent%", color = color, fontSize = 12.sp, lineHeight = 16.sp)
    }
}

/** 「あとで」のあとも見失わないように、更新の項目へたどるアイコンに点を付ける */
@Composable
fun UpdateDotIcon(app: AppState, glyph: Glyph, label: String) {
    val offered = app.updater.state.offered != null
    Box {
        GlyphIcon(glyph, if (offered) "$label（アプリの更新あり）" else label)
        if (offered) Box(Modifier.align(Alignment.TopEnd).size(8.dp).clip(CircleShape).background(LocalPalette.current.accent))
    }
}

@Composable
fun UpdateDialogs(app: AppState, busy: Boolean) {
    val updater = app.updater
    when (val s = updater.state) {
        // ほかのものを開いているうちは、割り込まない
        is UpdateState.Available -> if (s.ask && !busy && app.pendingOpen == null && app.sheet == null && app.selecting == null && app.fullscreen == null) AlertDialog(
            { updater.dismiss() }, title = { Text("新しいバージョン ${s.version}") }, text = { Text("更新すると、アプリが再起動します。") },
            confirmButton = { TextButton({ updater.start() }) { Text("更新する") } },
            dismissButton = { TextButton({ updater.postpone() }) { Text("あとで") } },
        )
        is UpdateState.Draft -> AlertDialog(
            { updater.dismiss() }, title = { Text("入力中の文章があります") }, text = { Text("更新すると消えます。") },
            confirmButton = { TextButton({ updater.loseDrafts() }) { Text("更新") } },
            dismissButton = { TextButton({ updater.dismiss() }) { Text("キャンセル") } },
        )
        is UpdateState.Failed -> AlertDialog(
            { updater.dismiss() }, title = { Text("更新できませんでした") }, text = { Text(s.message) },
            confirmButton = { TextButton({ updater.start() }) { Text("再試行") } },
            dismissButton = { TextButton({ updater.dismiss() }) { Text("閉じる") } },
        )
        else -> Unit
    }
}
