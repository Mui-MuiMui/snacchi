package app.snacchi.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import app.snacchi.AppState
import app.snacchi.tr
import app.snacchi.workspace.LaterTag
import app.snacchi.workspace.colorTag
import app.snacchi.workspace.createTag
import app.snacchi.workspace.orderTags
import app.snacchi.workspace.removeTag
import app.snacchi.workspace.renameTag
import app.snacchi.workspace.setManualOrder
import app.snacchi.workspace.tagName

/** タグの並べ方、名前、色、追加、削除。`tags` は画面の並びで、手で並べ替えたら `onReorder` に渡す */
@Composable
internal fun TagEditor(app: AppState, tags: List<LaterTag>, counts: Map<String, Int>, onReorder: (List<String>) -> Unit, onDone: () -> Unit) {
    val p = LocalPalette.current
    val focus = LocalFocusManager.current
    val manual = app.readLater.manualOrder
    // フォーカスを外すと、入力中の名前が確定する
    val done = { focus.clearFocus(); onDone() }
    BackHandler(onBack = done)
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }
    var added by rememberSaveable { mutableStateOf("") }
    val scroll = rememberScrollState()
    val drag = remember { TagDrag(scroll) }
    val current by rememberUpdatedState(tags.map { it.id })
    fun move(order: List<String>) {
        onReorder(order)
        app.editLater { list, now, _ -> list.orderTags(order, now) }
    }
    drag.AutoScroll()
    Column(Modifier.fillMaxSize().wrapContentWidth().widthIn(max = LIST_WIDTH)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            IconButton(done) { GlyphIcon(Glyph.Back, tr("戻る", "Back")) }
            Text(tr("タグの編集", "Edit tags"), Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 20.sp)
            TextButton(done, Modifier.heightIn(min = TOUCH)) { Text(tr("完了", "Done")) }
        }
        Column(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 16.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((value, label) in listOf(false to tr("最近使った順", "Recently used"), true to tr("手動", "Manual"))) {
                    FilterChip(manual == value, { app.editLater { list, now, _ -> list.setManualOrder(value, current, now) } }, { Text(label) }, Modifier.heightIn(min = TOUCH))
                }
            }
            Column(Modifier.weight(1f, fill = false).verticalScroll(scroll)) {
                val byId = tags.associateBy { it.id }
                (drag.order ?: tags.map { it.id }).forEach { id ->
                    val tag = byId[id] ?: return@forEach
                    key(id) {
                        val dragged = drag.id == id
                        Row(
                            Modifier.fillMaxWidth().onSizeChanged { drag.heights[id] = it.height }.zIndex(if (dragged) 1f else 0f)
                                .graphicsLayer { translationY = if (dragged) drag.offset else 0f }.background(if (dragged) p.chip else p.bg).padding(vertical = 4.dp),
                            Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
                        ) {
                            if (manual) {
                                val step = { by: Int ->
                                    val at = current.indexOf(id)
                                    val to = (at + by).coerceIn(current.indices)
                                    move(current.toMutableList().apply { add(to, removeAt(at)) })
                                    true
                                }
                                Box(
                                    Modifier.size(TOUCH).pointerInput(id) {
                                        detectDragGestures(
                                            onDragStart = { drag.start(id, current) },
                                            onDragEnd = { drag.end()?.let(::move) },
                                            onDragCancel = { drag.end() },
                                        ) { change, amount ->
                                            change.consume()
                                            drag.move(amount.y)
                                        }
                                    }.semantics {
                                        contentDescription = tr("「${tag.name}」を並べ替え", "Reorder “${tag.name}”")
                                        customActions = listOf(CustomAccessibilityAction(tr("上へ移動", "Move up")) { step(-1) }, CustomAccessibilityAction(tr("下へ移動", "Move down")) { step(1) })
                                    },
                                    Alignment.Center,
                                ) { GlyphIcon(Glyph.Grip, null, Modifier.size(20.dp), p.textMuted) }
                            }
                            TagNameField(app, tag, Modifier.weight(1f))
                            ColorButton(tag) { color -> app.editLater { list, now, _ -> list.colorTag(id, color, now) } }
                            IconButton({ focus.clearFocus(); deleting = id }, Modifier.size(TOUCH)) { GlyphIcon(Glyph.Close, tr("「${tag.name}」を削除", "Delete “${tag.name}”"), Modifier.size(18.dp), p.textMuted) }
                        }
                    }
                }
            }
            Box(Modifier.padding(vertical = 8.dp)) {
                NewTagField(added, { added = it }) {
                    app.editLater { list, now, _ -> list.createTag(added, now).first }
                    added = ""
                }
            }
        }
    }
    tags.find { it.id == deleting }?.let { tag ->
        val count = counts[tag.id] ?: 0
        AlertDialog(
            { deleting = null }, title = { Text(tr("「${tag.name}」を削除しますか？", "Delete the tag “${tag.name}”?")) },
            text = if (count == 0) null else {
                { Text(tr("付けている $count 件の投稿は残ります", if (count == 1) "The post it’s on stays in your list." else "The $count posts it’s on stay in your list.")) }
            },
            confirmButton = { TextButton({ deleting = null; app.editLater { list, now, record -> list.removeTag(tag.id, now, record) } }) { Text(tr("削除", "Delete"), color = p.danger) } },
            dismissButton = { TextButton({ deleting = null }) { Text(tr("キャンセル", "Cancel")) } },
        )
    }
}

/** 名前の入力。確定するか、ほかへ移ったときに変える */
@Composable
private fun TagNameField(app: AppState, tag: LaterTag, modifier: Modifier) {
    var name by rememberSaveable(tag.name) { mutableStateOf(tag.name) }
    var taken by remember(tag.name) { mutableStateOf(false) }
    var focused by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    fun commit() {
        val clean = tagName(name)
        var refused = false
        if (clean != null) app.editLater { list, now, _ -> list.renameTag(tag.id, clean, now) ?: list.also { refused = true } }
        taken = refused
        if (!refused) name = clean ?: tag.name
    }
    OutlinedTextField(
        name, { name = it; taken = false },
        modifier.onFocusChanged {
            if (focused && !it.isFocused) commit()
            focused = it.isFocused
        },
        singleLine = true, isError = taken,
        supportingText = if (!taken) null else {
            { Text(tr("同じ名前のタグがあります", "A tag with this name already exists")) }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
    )
}

private fun colorLabel(name: String?): String = when (name) {
    "red" -> tr("赤", "Red")
    "orange" -> tr("オレンジ", "Orange")
    "yellow" -> tr("黄", "Yellow")
    "green" -> tr("緑", "Green")
    "teal" -> tr("青緑", "Teal")
    "blue" -> tr("青", "Blue")
    "purple" -> tr("紫", "Purple")
    "pink" -> tr("ピンク", "Pink")
    else -> tr("色なし", "No color")
}

/** 色の丸。色なしは、輪だけ */
@Composable
private fun Swatch(name: String?) {
    val color = tagColor(name, LocalDark.current)
    Box(Modifier.size(22.dp).clip(CircleShape).background(color ?: Color.Transparent).border(2.dp, color ?: LocalPalette.current.borderStrong, CircleShape))
}

@Composable
private fun ColorButton(tag: LaterTag, onPick: (String?) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        val label = tr("「${tag.name}」の色：${colorLabel(tag.color)}", "Color of “${tag.name}”: ${colorLabel(tag.color)}")
        IconButton({ open = true }, Modifier.size(TOUCH).semantics { contentDescription = label }) { Swatch(tag.color) }
        DropdownMenu(open, { open = false }) {
            (listOf<String?>(null) + TAG_COLOR_NAMES).forEach { name ->
                DropdownMenuItem({ Text(colorLabel(name)) }, { open = false; onPick(name) }, leadingIcon = { Swatch(name) })
            }
        }
    }
}

/** 取っ手をドラッグしている間の並び */
private class TagDrag(private val scroll: ScrollState) {
    var id by mutableStateOf<String?>(null)
        private set
    var order by mutableStateOf<List<String>?>(null)
        private set
    var offset by mutableFloatStateOf(0f)
        private set
    val heights = mutableStateMapOf<String, Int>()

    fun start(tag: String, from: List<String>) {
        id = tag
        order = from
        offset = 0f
    }

    fun move(by: Float) {
        val list = order?.toMutableList() ?: return
        var at = list.indexOf(id)
        if (at < 0) return
        offset += by
        fun height(i: Int) = heights[list[i]] ?: Int.MAX_VALUE
        while (at < list.lastIndex && offset > height(at + 1) / 2) {
            offset -= height(at + 1)
            list.add(at + 1, list.removeAt(at))
            at++
        }
        while (at > 0 && offset < -height(at - 1) / 2) {
            offset += height(at - 1)
            list.add(at - 1, list.removeAt(at))
            at--
        }
        order = list
    }

    /** ドラッグした結果。動かしていなければ null */
    fun end(): List<String>? {
        val result = order
        id = null
        order = null
        offset = 0f
        return result
    }

    /** 見えている範囲の端まで持っていったら、送る */
    @Composable
    fun AutoScroll() {
        LaunchedEffect(id) {
            while (id != null) {
                withFrameNanos {}
                val list = order ?: break
                val top = list.take(list.indexOf(id)).sumOf { heights[it] ?: 0 } + offset - scroll.value
                val height = heights[id] ?: 0
                val step = when {
                    top < 0 -> maxOf(top, -height / 4f)
                    top + height > scroll.viewportSize -> minOf(top + height - scroll.viewportSize, height / 4f)
                    else -> 0f
                }
                // 指は動いていないので、送った分だけ、行が先へ進んだことになる
                if (step != 0f) move(scroll.scrollBy(step))
            }
        }
    }
}
