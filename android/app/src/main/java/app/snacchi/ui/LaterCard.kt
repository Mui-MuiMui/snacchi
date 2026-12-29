package app.snacchi.ui

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.tr
import app.snacchi.workspace.LaterPost
import app.snacchi.workspace.LaterTag
import app.snacchi.workspace.attach
import app.snacchi.workspace.createTag
import app.snacchi.workspace.detach
import app.snacchi.workspace.matches
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** 一覧の 1 件。`tags` は付いているタグ（画面の並びの順） */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun LaterCard(app: AppState, post: LaterPost, tags: List<LaterTag>, date: String, query: String, onTag: () -> Unit) {
    val p = LocalPalette.current
    val mark = p.accent.copy(alpha = 0.22f)
    val url = shortUrl(post.url)
    val id = post.account?.let { "@$it" }
    val title = post.name ?: id ?: url
    Column(Modifier.fillMaxWidth().clickable { app.openLater(post) }.padding(start = 16.dp, end = 4.dp)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 64.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            SiteMark(post.site, 36.dp)
            Column(Modifier.weight(1f).padding(top = 8.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(highlighted(title, query, mark), Modifier.weight(1f, fill = false).alignByBaseline(), fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (post.name != null && id != null) Text(highlighted(id, query, mark), Modifier.weight(1f, fill = false).alignByBaseline(), color = p.textMuted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                // 本文の後ろのほうに当たったときも見えるように、そのときは全部出す
                if (post.text != null) Text(highlighted(post.text, query, mark), fontSize = 14.sp, maxLines = if (matches(post.text, query).isEmpty()) 2 else Int.MAX_VALUE, overflow = TextOverflow.Ellipsis)
                else if (post.account != null) Text(url, color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(date, color = p.textMuted, fontSize = 13.sp)
            }
            if (post.thumb != null) LaterThumb(app.laterThumb(post.thumb))
            IconButton({ app.removeLater(post) }) { GlyphIcon(Glyph.Close, tr("$title を一覧から削除", "Remove $title from the list"), Modifier.size(18.dp), p.textMuted) }
        }
        FlowRow(Modifier.fillMaxWidth().padding(start = 48.dp, end = 12.dp), Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            tags.forEach { TagChip(it.name, it.color, query = query) }
            TextButton(onTag, Modifier.heightIn(min = TOUCH), contentPadding = PaddingValues(horizontal = 8.dp)) { Text(tr("＋ タグ", "+ Tag"), fontSize = 13.sp) }
        }
    }
}

/** 投稿のタグを付け外しする、下から出るシート */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
internal fun TaggingSheet(app: AppState, post: LaterPost, tags: List<LaterTag>, onClose: () -> Unit) {
    var name by rememberSaveable { mutableStateOf("") }
    val add = {
        app.editLater { list, now, _ ->
            val (made, id) = list.createTag(name, now)
            if (id == null) made else made.attach(post.url, id, now)
        }
        name = ""
    }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.imePadding().padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            Text(tr("タグ", "Tags"), fontWeight = FontWeight.Bold, fontSize = 18.sp)
            FlowRow(Modifier.weight(1f, fill = false).fillMaxWidth().verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                tags.forEach { t ->
                    val on = t.id in post.tags
                    TagChip(t.name, t.color, selected = on) {
                        app.editLater { list, now, _ -> if (on) list.detach(post.url, t.id, now) else list.attach(post.url, t.id, now) }
                    }
                }
            }
            NewTagField(name, { name = it }, add)
        }
    }
}

/** 新しいタグの名前と「追加」 */
@Composable
internal fun NewTagField(name: String, onName: (String) -> Unit, onAdd: () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        // 日本語の変換を確定する Enter は IME が受け取るので、ここには来ない
        OutlinedTextField(
            name, onName, Modifier.weight(1f), label = { Text(tr("新しいタグ", "New tag")) }, singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { if (name.isNotBlank()) onAdd() }),
        )
        TextButton(onAdd, Modifier.heightIn(min = TOUCH), enabled = name.isNotBlank()) { Text(tr("追加", "Add")) }
    }
}

/** 読むまでと、読めないときは、場所だけを空ける */
@Composable
private fun LaterThumb(file: File) {
    val image by produceState<ImageBitmap?>(null, file) {
        value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(file.path)?.asImageBitmap() }
    }
    Box(Modifier.padding(vertical = 8.dp).size(72.dp).clip(RoundedCornerShape(4.dp)).background(LocalPalette.current.chip)) {
        image?.let { Image(it, null, Modifier.fillMaxSize()) }
    }
}
