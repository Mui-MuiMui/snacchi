package app.snacchi.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.plural
import app.snacchi.tr
import app.snacchi.workspace.Column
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

/** 設定の「カラムのセット」。追加、並べ替え。押すと、中のカラムと名前を変えられる */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SetList(app: AppState) {
    val ws = app.workspace
    val p = LocalPalette.current
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    /** 追加するセットに、今のセットをコピーするか。null なら追加していない */
    var adding by remember { mutableStateOf<Boolean?>(null) }
    ws.sets.forEachIndexed { i, s ->
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).clip(RoundedCornerShape(8.dp)).clickable { editing = s.id }.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(s.name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(columnCount(ws.columns.count { it.set == s.id }), color = p.textMuted, fontSize = 13.sp)
                GlyphIcon(Glyph.Forward, tr("編集", "Edit"), Modifier.size(16.dp), p.textMuted)
            }
            if (ws.sets.size > 1) {
                IconButton({ app.dispatch(Command.MoveSet(s.id, i - 1)) }, enabled = i > 0, colors = softIconColors()) { GlyphIcon(Glyph.Up, tr("${s.name} を上へ移動", "Move ${s.name} up"), Modifier.size(18.dp), LocalContentColor.current) }
                IconButton({ app.dispatch(Command.MoveSet(s.id, i + 1)) }, enabled = i < ws.sets.lastIndex, colors = softIconColors()) { GlyphIcon(Glyph.Down, tr("${s.name} を下へ移動", "Move ${s.name} down"), Modifier.size(18.dp), LocalContentColor.current) }
            }
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SoftButton({ adding = false }, glyph = Glyph.Plus) { Text(tr("セットを追加", "Add set")) }
        if (ws.shown.isNotEmpty()) SoftButton({ adding = true }, glyph = Glyph.Copy) { Text(copyLabel(ws), maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }
    ws.sets.find { it.id == editing }?.let { SetSheet(app, it) { editing = null } }
    adding?.let { copy -> SetNameDialog(if (copy) copyLabel(ws) else tr("セットを追加", "Add set"), ws.freeSetName(), tr("追加", "Add"), { adding = null }) { app.dispatch(Command.AddSet(it, copy)) } }
}

private fun columnCount(n: Int) = tr("$n カラム", plural(n, "column"))

private fun copyLabel(ws: Workspace): String {
    val name = ws.sets.first { it.id == ws.currentSet }.name
    return tr("「$name」をコピーして追加", "Duplicate “$name”")
}

@Composable
private fun SetNameDialog(title: String, initial: String, action: String, onClose: () -> Unit, onDone: (String) -> Boolean) {
    var name by remember { mutableStateOf(initial) }
    AlertDialog(
        onClose, title = { Text(title) },
        text = { OutlinedTextField(name, { name = it }, label = { Text(tr("名前", "Name")) }, singleLine = true) },
        confirmButton = { Button({ if (onDone(name)) onClose() }, enabled = name.isNotBlank()) { Text(action) } },
        dismissButton = { PlainButton(onClose) { Text(tr("キャンセル", "Cancel")) } },
    )
}

/** 1 つのセットの中身。カラムの追加、並べ替え、別のセットへの移動、閉じると、セットの名前の変更と削除 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SetSheet(app: AppState, set: ColumnSet, onClose: () -> Unit) {
    val p = LocalPalette.current
    val columns = app.workspace.columns.filter { it.set == set.id }
    val others = app.workspace.sets.filter { it.id != set.id }
    var renaming by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    var adding by rememberSaveable { mutableStateOf(false) }
    var closing by remember { mutableStateOf<Column?>(null) }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(set.name, Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                SoftButton({ renaming = true }, glyph = Glyph.Pencil) { Text(tr("名前を変更", "Rename")) }
            }
            if (columns.isEmpty()) Text(tr("カラムがありません", "No columns"), color = p.textMuted)
            columns.forEachIndexed { i, c ->
                val name = app.workspace.profileOf(c)?.name ?: ""
                Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), verticalAlignment = Alignment.CenterVertically) {
                    SiteMark(c, 32.dp)
                    ColumnText(name, app.host(c).state.url, Modifier.weight(1f).padding(start = 12.dp))
                    IconButton({ app.dispatch(Command.MoveColumn(c.id, i - 1)) }, enabled = i > 0, colors = softIconColors()) { GlyphIcon(Glyph.Up, tr("$name を上へ移動", "Move $name up"), Modifier.size(18.dp), LocalContentColor.current) }
                    IconButton({ app.dispatch(Command.MoveColumn(c.id, i + 1)) }, enabled = i < columns.lastIndex, colors = softIconColors()) { GlyphIcon(Glyph.Down, tr("$name を下へ移動", "Move $name down"), Modifier.size(18.dp), LocalContentColor.current) }
                    Box {
                        var menu by remember(c.id) { mutableStateOf(false) }
                        IconButton({ menu = true }) { GlyphIcon(Glyph.More, tr("$name のメニュー", "Menu for $name"), Modifier.size(18.dp)) }
                        DropdownMenu(menu, { menu = false }) {
                            others.forEach { s -> DropdownMenuItem({ Text(tr("「${s.name}」に移動", "Move to “${s.name}”"), maxLines = 1, overflow = TextOverflow.Ellipsis) }, { menu = false; app.dispatch(Command.MoveColumnToSet(c.id, s.id)) }) }
                            DropdownMenuItem({ Text(tr("このカラムを閉じる", "Close column"), color = p.danger) }, { menu = false; closing = c })
                        }
                    }
                }
            }
            Button({ adding = true }, Modifier.fillMaxWidth()) { GlyphLabel(Glyph.Plus, tr("カラムを追加", "Add column")) }
            if (others.isNotEmpty()) SoftButton({ deleting = true }, Modifier.fillMaxWidth(), danger = true, glyph = Glyph.Trash) { Text(tr("セットを削除", "Delete set")) }
        }
    }
    if (adding) AddToSet(app, set.id) { adding = false }
    if (renaming) SetNameDialog(tr("セット名を変更", "Rename set"), set.name, tr("保存", "Save"), { renaming = false }) { app.dispatch(Command.RenameSet(set.id, it)) }
    if (deleting) {
        ConfirmDialog(
            tr("「${set.name}」を削除しますか？", "Delete “${set.name}”?"),
            if (columns.isEmpty()) null else tr("このセットの ${columns.size} カラムも閉じます。入力中の文章があれば消えます。ログイン情報は残ります。", "This also closes ${plural(columns.size, "column")} in this set. Any unsent text will be lost. You’ll stay logged in."),
            tr("削除", "Delete"), { deleting = false },
        ) { onClose(); app.dispatch(Command.DeleteSet(set.id)) }
    }
    closing?.let { c ->
        val name = app.workspace.profileOf(c)?.name ?: ""
        ConfirmDialog(
            tr("「$name」のカラムを閉じますか？", "Close the “$name” column?"), tr("入力中の文章があれば消えます。ログイン情報は残ります。", "Any unsent text will be lost. You’ll stay logged in."),
            tr("閉じる", "Close"), { closing = null },
        ) { app.dispatch(Command.RemoveColumn(c.id)) }
    }
}

@Composable
private fun ConfirmDialog(title: String, text: String?, action: String, onClose: () -> Unit, onConfirm: () -> Unit) = AlertDialog(
    onClose, title = { Text(title) }, text = text?.let { { Text(it) } },
    confirmButton = { DangerButton({ onClose(); onConfirm() }) { Text(action) } },
    dismissButton = { PlainButton(onClose) { Text(tr("キャンセル", "Cancel")) } },
)
