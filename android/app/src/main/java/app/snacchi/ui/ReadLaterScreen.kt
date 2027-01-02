package app.snacchi.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.Lang
import app.snacchi.Langs
import app.snacchi.tr
import app.snacchi.workspace.LaterFilter
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.matching
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

internal val LIST_WIDTH = 640.dp

/** この幅からは、検索欄をタイトルの横に置く */
private val SEARCH_BESIDE_TITLE = 600.dp

/** 「あとで見る」に入れた投稿の一覧 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReadLaterScreen(app: AppState, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val p = LocalPalette.current
    val locale = if (Langs.now == Lang.Ja) Locale.JAPANESE else Locale.ENGLISH
    val date = remember(locale) { DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale).withZone(ZoneId.systemDefault()) }
    val all = app.readLater.posts

    // タグの順は、開いている間は動かさない。手で並べ替えたときと、並べ方を変えたときを除く。新しいタグは後ろに足す
    val byId = app.readLater.tags.associateBy { it.id }
    val manual = app.readLater.manualOrder
    var snapshot by rememberSaveable { mutableStateOf<List<String>>(ArrayList(byId.keys)) }
    var snapshotManual by rememberSaveable { mutableStateOf(manual) }
    val order = if (manual != snapshotManual) ArrayList(byId.keys) else ArrayList(snapshot.filter { it in byId } + byId.keys.filter { it !in snapshot })
    SideEffect {
        snapshot = order
        snapshotManual = manual
    }
    val tags = order.map { byId.getValue(it) }

    val sites = SiteId.entries.filter { s -> all.any { it.site == s } }
    var pickedSite by rememberSaveable { mutableStateOf<SiteId?>(null) }
    // 絞り込んだ SNS の投稿をすべて削除したら、全部に戻す
    val site = pickedSite?.takeIf { sites.size > 1 && it in sites }
    var pickedTags by rememberSaveable { mutableStateOf<List<String>>(ArrayList()) }
    var pickedUntagged by rememberSaveable { mutableStateOf(false) }
    val picked = pickedTags.filter { it in byId }
    val untagged = pickedUntagged && tags.isNotEmpty()
    var query by rememberSaveable { mutableStateOf("") }
    var expanded by rememberSaveable { mutableStateOf(false) }
    var editing by rememberSaveable { mutableStateOf(false) }
    var tagging by rememberSaveable { mutableStateOf<String?>(null) }
    val scroll = rememberLazyListState()
    val focus = LocalFocusManager.current

    val matched = all.matching(LaterFilter(query, picked.toSet(), app.laterAnyTag, untagged, site), byId.mapValues { it.value.name }).mapTo(HashSet()) { it.url }
    // タグを付け外ししている投稿は、条件から外れても、閉じるまで残す
    val posts = all.filter { it.url in matched || it.url == tagging }
    val counts = all.flatMap { it.tags }.groupingBy { it }.eachCount()

    // 何もしない入力の受け口。ないと、余白を触ったときに、後ろの画面が押される
    BoxWithConstraints(Modifier.fillMaxSize().background(p.bg).pointerInput(Unit) {}.safeDrawingPadding()) {
        val beside = maxWidth >= SEARCH_BESIDE_TITLE
        val search: @Composable (Modifier) -> Unit = { modifier ->
            OutlinedTextField(
                query, { query = it }, modifier, placeholder = { Text(tr("検索", "Search")) }, singleLine = true,
                leadingIcon = { GlyphIcon(Glyph.Search, null, Modifier.size(18.dp), p.textMuted) },
                trailingIcon = if (query.isEmpty()) null else {
                    { IconButton({ query = "" }) { GlyphIcon(Glyph.Close, tr("検索欄を消去", "Clear search"), Modifier.size(16.dp), p.textMuted) } }
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
            )
        }
        if (editing) {
            TagEditor(app, tags, counts, { snapshot = ArrayList(it) }) { editing = false }
            return@BoxWithConstraints
        }
        Column(Modifier.align(Alignment.TopCenter).widthIn(max = LIST_WIDTH).fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 16.dp, top = 4.dp, bottom = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                IconButton(onClose) { GlyphIcon(Glyph.Back, tr("戻る", "Back")) }
                Text(tr("あとで見る", "Saved for later"), fontWeight = FontWeight.Bold, fontSize = 20.sp)
                if (beside) search(Modifier.weight(1f).padding(start = 8.dp)) else Spacer(Modifier.weight(1f))
                if (app.syncer.connected && app.syncChoices.later.on) SyncButton(app)
            }
            LazyColumn(Modifier.fillMaxSize(), scroll) {
                item(key = "header") {
                    Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(4.dp)) {
                        if (!beside) search(Modifier.fillMaxWidth())
                        if (tags.isNotEmpty()) {
                            TagTabs(
                                tags, counts, all.size, all.count { post -> post.tags.none { it in byId } }, picked, untagged, expanded,
                                onAll = { pickedTags = ArrayList(); pickedUntagged = false },
                                onUntagged = { pickedUntagged = !untagged; pickedTags = ArrayList() },
                                onTag = { id -> pickedTags = ArrayList(if (id in picked) picked - id else picked + id); pickedUntagged = false },
                                onExpand = { expanded = !expanded },
                                onEdit = { focus.clearFocus(); editing = true },
                            )
                        }
                        if (picked.size > 1) {
                            SingleChoiceSegmentedButtonRow(Modifier.widthIn(max = 360.dp).fillMaxWidth()) {
                                listOf(false to tr("すべて含む", "All of these"), true to tr("どれかを含む", "Any of these")).forEachIndexed { i, (any, label) ->
                                    SegmentedButton(app.laterAnyTag == any, { app.chooseAnyTag(any) }, SegmentedButtonDefaults.itemShape(i, 2), Modifier.heightIn(min = TOUCH)) { Text(label, fontSize = 13.sp) }
                                }
                            }
                        }
                        if (sites.size > 1) {
                            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                                FilterChip(site == null, { pickedSite = null }, { Text(tr("すべて", "All")) })
                                sites.forEach { s -> FilterChip(s == site, { pickedSite = s }, { Text(s.label) }) }
                            }
                        }
                        if (all.isEmpty()) Text(tr("投稿を長押しして「あとで見る」を選ぶと、ここに追加されます", "Touch and hold a post, then tap “Save for later” to add it here."), Modifier.padding(vertical = 8.dp), color = p.textMuted)
                        else if (posts.isEmpty()) Text(tr("見つかりませんでした", "No matches"), Modifier.padding(vertical = 8.dp), color = p.textMuted)
                    }
                }
                items(posts, { it.url }) { post ->
                    LaterCard(app, post, tags.filter { it.id in post.tags }, date.format(Instant.ofEpochSecond(post.savedAt)), query) { focus.clearFocus(); tagging = post.url }
                }
            }
        }
    }
    all.find { it.url == tagging }?.let { TaggingSheet(app, it, tags) { tagging = null } }
}
