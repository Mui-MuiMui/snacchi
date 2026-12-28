package app.snacchi.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.Lang
import app.snacchi.Langs
import app.snacchi.tr
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** 「あとで見る」に入れた投稿の一覧 */
@Composable
fun ReadLaterScreen(app: AppState, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val p = LocalPalette.current
    val locale = if (Langs.now == Lang.Ja) Locale.JAPANESE else Locale.ENGLISH
    val date = remember(locale) { DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale).withZone(ZoneId.systemDefault()) }
    val posts = app.readLater.posts

    // 何もしない入力の受け口。ないと、余白を触ったときに、後ろの画面が押される
    Column(Modifier.fillMaxSize().background(p.bg).pointerInput(Unit) {}.safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClose) { GlyphIcon(Glyph.Back, tr("戻る", "Back")) }
            Text(tr("あとで見る", "Saved for later"), fontWeight = FontWeight.Bold, fontSize = 20.sp)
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
                        if (post.account != null) Text(url, color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(date.format(Instant.ofEpochSecond(post.savedAt)), color = p.textMuted, fontSize = 13.sp)
                    }
                    IconButton({ app.removeLater(post) }) { GlyphIcon(Glyph.Close, tr("$name を一覧から削除", "Remove $name from the list"), Modifier.size(18.dp), p.textMuted) }
                }
            }
        }
    }
}
