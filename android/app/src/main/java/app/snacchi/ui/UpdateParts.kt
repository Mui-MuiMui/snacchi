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

/** 新しい版があるときだけ出すボタン。更新中は、進み具合に変わる */
@Composable
fun UpdateButton(app: AppState) {
    val percent = when (val s = app.updater.state) {
        is UpdateState.Available -> null
        is UpdateState.Downloading -> s.percent
        is UpdateState.Installing -> 100
        else -> return
    }
    if (percent != null) {
        Box(Modifier.size(48.dp), Alignment.Center) { Text("$percent%", color = LocalPalette.current.textMuted, fontSize = 13.sp) }
        return
    }
    IconButton({ app.updater.start() }, Modifier.size(48.dp)) {
        Box {
            GlyphIcon(Glyph.Update, "アプリを更新")
            Box(Modifier.align(Alignment.TopEnd).size(8.dp).clip(CircleShape).background(LocalPalette.current.accent))
        }
    }
}

@Composable
fun UpdateDialogs(app: AppState, busy: Boolean) {
    val updater = app.updater
    when (val s = updater.state) {
        // ほかのものを開いているうちは、割り込まない
        is UpdateState.Available -> if (s.ask && !busy && app.pendingOpen == null && app.sheet == null && app.fullscreen == null) AlertDialog(
            { updater.dismiss() }, title = { Text("新しい版 ${s.version}") }, text = { Text("更新すると、アプリを開き直します。") },
            confirmButton = { TextButton({ updater.start() }) { Text("更新する") } },
            dismissButton = { TextButton({ updater.postpone() }) { Text("あとで") } },
        )
        is UpdateState.Draft -> AlertDialog(
            { updater.dismiss() }, title = { Text("書きかけの文があります") }, text = { Text("更新すると消えます。") },
            confirmButton = { TextButton({ updater.loseDrafts() }) { Text("更新") } },
            dismissButton = { TextButton({ updater.dismiss() }) { Text("キャンセル") } },
        )
        is UpdateState.Failed -> AlertDialog(
            { updater.dismiss() }, title = { Text("更新できませんでした") }, text = { Text(s.message) },
            confirmButton = { TextButton({ updater.start() }) { Text("もう一度") } },
            dismissButton = { TextButton({ updater.dismiss() }) { Text("閉じる") } },
        )
        else -> Unit
    }
}
