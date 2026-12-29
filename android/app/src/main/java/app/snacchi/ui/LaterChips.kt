package app.snacchi.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.tr
import app.snacchi.workspace.LaterTag
import app.snacchi.workspace.matches

/** 指で押せる大きさ（`design/tokens.json` の `touch-min`） */
internal val TOUCH = 44.dp

/** 検索の言葉に当たる部分に下線を引く。`fill` は地の色も付ける */
internal fun highlighted(text: String, query: String, fill: Color = Color.Unspecified): AnnotatedString = buildAnnotatedString {
    append(text)
    for (range in matches(text, query)) addStyle(SpanStyle(textDecoration = TextDecoration.Underline, background = fill), range.first, range.last + 1)
}

/** タグの丸い札。色があれば、その色の文字と薄い地。`onClick` があれば押せて、`selected` のときは塗りつぶす */
@Composable
internal fun TagChip(label: String, color: String?, modifier: Modifier = Modifier, selected: Boolean = false, query: String = "", count: Int? = null, onClick: (() -> Unit)? = null) {
    val p = LocalPalette.current
    val tint = tagColor(color, LocalDark.current)
    val solid = tint ?: p.accent
    val background = if (selected) solid else tint?.copy(alpha = 0.14f)?.compositeOver(p.bg) ?: p.chip
    val text = if (selected) p.surface else tint ?: p.text
    val border = if (selected) solid else if (tint == null) p.border else Color.Transparent
    val press = if (onClick == null) Modifier else Modifier.clip(CircleShape).toggleable(selected, role = Role.Checkbox) { onClick() }.heightIn(min = TOUCH).widthIn(min = TOUCH)
    Box(modifier.then(press), Alignment.Center) {
        Row(
            Modifier.clip(CircleShape).background(background).border(1.dp, border, CircleShape).padding(horizontal = 10.dp, vertical = if (onClick == null) 3.dp else 7.dp),
            Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
        ) {
            val size = if (onClick == null) 12.sp else 14.sp
            Text(highlighted(label, query), Modifier.widthIn(max = 200.dp), color = text, fontSize = size, fontWeight = if (selected) FontWeight.Bold else null, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (count != null) Text(count.toString(), color = text, fontSize = 12.sp)
        }
    }
}

/**
 * タグのタブの列。「すべて」「タグなし」、タグの順に 1 行に並べ、入りきらないタグは「…」にまとめる。
 * 選んでいるタグは、隠れる位置にあっても列に出す
 */
@Composable
internal fun TagTabs(
    tags: List<LaterTag>, counts: Map<String, Int>, total: Int, untaggedCount: Int,
    picked: List<String>, untagged: Boolean, expanded: Boolean,
    onAll: () -> Unit, onUntagged: () -> Unit, onTag: (String) -> Unit, onExpand: () -> Unit, onEdit: () -> Unit,
) {
    val p = LocalPalette.current
    val selected = tags.map { it.id in picked }
    Layout(
        {
            TagChip(tr("すべて", "All"), null, selected = picked.isEmpty() && !untagged, count = total, onClick = onAll)
            TagChip(tr("タグなし", "Untagged"), null, selected = untagged, count = untaggedCount, onClick = onUntagged)
            tags.forEach { t -> TagChip(t.name, t.color, selected = t.id in picked, count = counts[t.id] ?: 0, onClick = { onTag(t.id) }) }
            val state = if (expanded) tr("開いています", "Expanded") else tr("閉じています", "Collapsed")
            Box(
                Modifier.size(TOUCH).clip(CircleShape).background(if (expanded) p.chip else Color.Transparent).clickable(onClick = onExpand)
                    .semantics { contentDescription = tr("すべてのタグ", "All tags"); stateDescription = state },
                Alignment.Center,
            ) { GlyphIcon(Glyph.More, null, Modifier.size(20.dp)) }
            Box(Modifier.size(TOUCH).clip(CircleShape).clickable(onClick = onEdit), Alignment.Center) { GlyphIcon(Glyph.Pencil, tr("タグの編集", "Edit tags"), Modifier.size(18.dp)) }
        },
        Modifier.fillMaxWidth(),
    ) { measurables, constraints ->
        val items = measurables.map { it.measure(constraints.copy(minWidth = 0, minHeight = 0)) }
        val gap = 4.dp.roundToPx()
        val edit = items.last()
        val more = items[items.size - 2]
        val room = constraints.maxWidth - edit.width - gap
        val fixed = items.subList(0, 2)
        val chips = items.subList(2, items.size - 2)
        val overflows = (fixed + chips).sumOf { it.width + gap } - gap > room
        val shown = if (!overflows || expanded) chips else {
            var used = (fixed + chips.filterIndexed { i, _ -> selected[i] }).sumOf { it.width + gap } + more.width
            var full = false
            chips.filterIndexed { i, chip ->
                if (selected[i]) return@filterIndexed true
                full = full || used + chip.width + gap > room
                if (!full) used += chip.width + gap
                !full
            }
        }
        var x = 0
        var y = 0
        val places = (fixed + shown + listOfNotNull(more.takeIf { overflows })).map { item ->
            if (x > 0 && x + item.width > room) {
                x = 0
                y += TOUCH.roundToPx()
            }
            Triple(item, x, y).also { x += item.width + gap }
        }
        layout(constraints.maxWidth, y + TOUCH.roundToPx()) {
            places.forEach { (item, left, top) -> item.placeRelative(left, top) }
            edit.placeRelative(constraints.maxWidth - edit.width, 0)
        }
    }
}
