package app.snacchi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.plural
import app.snacchi.tr
import app.snacchi.workspace.ColumnSet
import app.snacchi.workspace.Command
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.freeSetName

/** カラムのセットの切り替え。セットが 1 つだけのときは出さない */
@Composable
fun SetTabs(app: AppState, modifier: Modifier = Modifier) {
    val ws = app.workspace
    if (ws.sets.size < 2) return
    val p = LocalPalette.current
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        ws.sets.forEach { s ->
            val here = s.id == ws.currentSet
            val unread = !here && ws.columns.any { it.set == s.id && app.host(it).state.newItems > 0 }
            FilterChip(
                here, { app.switchSet(s.id) }, { Text(s.name, Modifier.widthIn(max = 200.dp), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                trailingIcon = if (unread) ({ Box(Modifier.size(8.dp).clip(CircleShape).background(p.accent).semantics { contentDescription = tr("新着あり", "New posts") }) }) else null,
            )
        }
    }
}

/** 設定の「カラムのセット」。追加、名前の変更、並べ替え、削除 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SetList(app: AppState) {
    val ws = app.workspace
    val p = LocalPalette.current
    var editing by remember { mutableStateOf<ColumnSet?>(null) }
    /** 追加するセットに、今のセットをコピーするか。null なら追加していない */
    var adding by remember { mutableStateOf<Boolean?>(null) }
    ws.sets.forEachIndexed { i, s ->
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).clip(RoundedCornerShape(8.dp)).clickable { editing = s }.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(s.name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(columnCount(ws.columns.count { it.set == s.id }), color = p.textMuted, fontSize = 13.sp)
                GlyphIcon(Glyph.Forward, tr("編集", "Edit"), Modifier.size(16.dp), p.textMuted)
            }
            if (ws.sets.size > 1) {
                IconButton({ app.dispatch(Command.MoveSet(s.id, i - 1)) }, enabled = i > 0) { GlyphIcon(Glyph.Up, tr("${s.name} を上へ移動", "Move ${s.name} up"), Modifier.size(18.dp), LocalContentColor.current) }
                IconButton({ app.dispatch(Command.MoveSet(s.id, i + 1)) }, enabled = i < ws.sets.lastIndex) { GlyphIcon(Glyph.Down, tr("${s.name} を下へ移動", "Move ${s.name} down"), Modifier.size(18.dp), LocalContentColor.current) }
            }
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton({ adding = false }) { Text(tr("セットを追加", "Add set")) }
        if (ws.shown.isNotEmpty()) OutlinedButton({ adding = true }) { Text(copyLabel(ws), maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }
    editing?.let { SetDialog(app, it) { editing = null } }
    adding?.let { copy -> SetNameDialog(if (copy) copyLabel(ws) else tr("セットを追加", "Add set"), ws.freeSetName(), tr("追加", "Add"), { adding = null }) { app.dispatch(Command.AddSet(it, copy)) } }
}

private fun columnCount(n: Int) = tr("$n カラム", plural(n, "column"))

private fun copyLabel(ws: Workspace): String {
    val name = ws.sets.first { it.id == ws.currentSet }.name
    return tr("「$name」をコピーして追加", "Duplicate “$name”")
}

@Composable
private fun SetNameDialog(title: String, initial: String, action: String, onClose: () -> Unit, dismiss: @Composable () -> Unit = { TextButton(onClose) { Text(tr("キャンセル", "Cancel")) } }, onDone: (String) -> Boolean) {
    var name by remember { mutableStateOf(initial) }
    AlertDialog(
        onClose, title = { Text(title) },
        text = { OutlinedTextField(name, { name = it }, label = { Text(tr("名前", "Name")) }, singleLine = true) },
        confirmButton = { TextButton({ if (onDone(name)) onClose() }, enabled = name.isNotBlank()) { Text(action) } },
        dismissButton = dismiss,
    )
}

@Composable
private fun SetDialog(app: AppState, set: ColumnSet, onClose: () -> Unit) {
    var deleting by remember { mutableStateOf(false) }
    val danger = LocalPalette.current.danger
    if (!deleting) {
        val delete: @Composable () -> Unit = { if (app.workspace.sets.size > 1) TextButton({ deleting = true }) { Text(tr("削除", "Delete"), color = danger) } }
        return SetNameDialog(tr("カラムのセット", "Column set"), set.name, tr("保存", "Save"), onClose, delete) { app.dispatch(Command.RenameSet(set.id, it)) }
    }
    val closing = app.workspace.columns.count { it.set == set.id }
    AlertDialog(
        onClose, title = { Text(tr("「${set.name}」を削除しますか？", "Delete “${set.name}”?")) },
        text = if (closing > 0) ({ Text(tr("このセットの $closing カラムも閉じます。入力中の文章があれば消えます。ログイン情報は残ります。", "This also closes ${plural(closing, "column")} in this set. Any unsent text will be lost. You’ll stay logged in.")) }) else null,
        confirmButton = { TextButton({ app.dispatch(Command.DeleteSet(set.id)); onClose() }) { Text(tr("削除", "Delete"), color = danger) } },
        dismissButton = { TextButton(onClose) { Text(tr("キャンセル", "Cancel")) } },
    )
}
