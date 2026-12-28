package app.snacchi.ui

import androidx.activity.compose.BackHandler
import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.Lang
import app.snacchi.Langs
import app.snacchi.tr
import app.snacchi.workspace.SiteId
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** 「あとで見る」に入れた投稿の一覧 */
@Composable
fun ReadLaterScreen(app: AppState, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val p = LocalPalette.current
    val locale = if (Langs.now == Lang.Ja) Locale.JAPANESE else Locale.ENGLISH
    val date = remember(locale) { DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale).withZone(ZoneId.systemDefault()) }
    val all = app.readLater.posts
    val sites = SiteId.entries.filter { s -> all.any { it.site == s } }
    var picked by rememberSaveable { mutableStateOf<SiteId?>(null) }
    // 絞り込んだ SNS の投稿をすべて削除したら、全部に戻す
    val site = picked?.takeIf { sites.size > 1 && it in sites }
    val posts = if (site == null) all else all.filter { it.site == site }

    // 何もしない入力の受け口。ないと、余白を触ったときに、後ろの画面が押される
    Column(Modifier.fillMaxSize().background(p.bg).pointerInput(Unit) {}.safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 16.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClose) { GlyphIcon(Glyph.Back, tr("戻る", "Back")) }
            Text(tr("あとで見る", "Saved for later"), fontWeight = FontWeight.Bold, fontSize = 20.sp)
            Spacer(Modifier.weight(1f))
            if (app.syncer.connected) SyncButton(app)
        }
        if (sites.size > 1) {
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
                FilterChip(site == null, { picked = null }, { Text(tr("すべて", "All")) })
                sites.forEach { s -> FilterChip(s == site, { picked = s }, { Text(s.label) }) }
            }
        }
        if (posts.isEmpty()) Text(tr("投稿を長押しして「あとで見る」を選ぶと、ここに追加されます", "Touch and hold a post, then tap “Save for later” to add it here."), Modifier.padding(horizontal = 16.dp, vertical = 8.dp), color = p.textMuted)
        LazyColumn(Modifier.fillMaxSize().widthIn(max = 640.dp).align(Alignment.CenterHorizontally)) {
            items(posts, { it.url }) { post ->
                val url = shortUrl(post.url)
                val name = post.account?.let { "@$it" } ?: url
                Row(Modifier.fillMaxWidth().clickable { app.openLater(post) }.heightIn(min = 64.dp).padding(start = 16.dp, end = 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    SiteMark(post.site, 36.dp)
                    Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
                        Text(name, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (post.text != null) Text(post.text, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        else if (post.account != null) Text(url, color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(date.format(Instant.ofEpochSecond(post.savedAt)), color = p.textMuted, fontSize = 13.sp)
                    }
                    if (post.thumb != null) LaterThumb(app.laterThumb(post.thumb))
                    IconButton({ app.removeLater(post) }) { GlyphIcon(Glyph.Close, tr("$name を一覧から削除", "Remove $name from the list"), Modifier.size(18.dp), p.textMuted) }
                }
            }
        }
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
