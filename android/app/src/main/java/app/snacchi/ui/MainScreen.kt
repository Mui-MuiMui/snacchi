package app.snacchi.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.ViewConfiguration
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.compose.ui.viewinterop.AndroidView
import app.snacchi.AppState
import app.snacchi.PendingOpen
import app.snacchi.media.PostAction
import app.snacchi.plural
import app.snacchi.site.ColumnHost
import app.snacchi.site.DragAxis
import app.snacchi.site.MediaKind
import app.snacchi.site.PostLink
import app.snacchi.site.outsideHost
import app.snacchi.tr
import app.snacchi.workspace.Column
import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import kotlin.math.roundToInt
import kotlin.math.sign

/** カラムの中身。画面を開閉してもページを貼り直さず、同じものを動かす（貼り直すと、描き直すまで白くなる） */
private typealias Bodies = (Column) -> @Composable (Boolean, Modifier) -> Unit

private val WIDE = 600.dp
private val SIDEBAR = 60.dp
private val GAP = 8.dp

/** 1 カラムに要る幅。Fold の内側の画面（およそ 690dp）で、2 カラムが収まる */
private val COLUMN_MIN = 300.dp

/** 横並びのカラムの幅。半端に切れないように、画面に収まる数で割る */
internal fun fittedWidth(room: Dp, count: Int): Dp {
    val fit = ((room + GAP) / (COLUMN_MIN + GAP)).toInt().coerceIn(1, count.coerceAtLeast(1))
    return ((room - GAP * (fit - 1)) / fit).coerceAtMost(600.dp)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(app: AppState) {
    var adding by rememberSaveable { mutableStateOf(false) }
    /** 登録済みのカラムとプロファイルから選んで足す */
    var reusing by rememberSaveable { mutableStateOf(false) }
    var menu by rememberSaveable { mutableStateOf<String?>(null) }
    val columns = app.workspace.shown
    val p = LocalPalette.current
    val moved = remember { mutableMapOf<String, @Composable (Boolean, Modifier) -> Unit>() }
    val bodies: Bodies = { c -> moved.getOrPut(c.id) { movableContentOf { on, modifier -> SiteBody(app.host(c), on, modifier) } } }
    SideEffect { moved.keys.retainAll(app.workspace.columns.map { it.id }.toSet()) }

    BoxWithConstraints(Modifier.fillMaxSize().background(p.bg)) {
        val wide = maxWidth >= WIDE
        LaunchedEffect(wide) { app.setLayout(wide) }
        // 別のセットのカラムは、隠して置いておく。画面から外すと、通知するカラムのページが止まるおそれがあり、切り替えたときも描き直すまで白くなる
        Box(Modifier.fillMaxSize().safeDrawingPadding()) {
            app.workspace.sets.filter { it.id != app.workspace.currentSet }.forEach { s ->
                val parked = app.workspace.columns.filter { it.set == s.id }
                val width = if (wide) fittedWidth(this@BoxWithConstraints.maxWidth - SIDEBAR - GAP, parked.size) else this@BoxWithConstraints.maxWidth
                parked.forEach { c -> key(c.id) { bodies(c)(false, Modifier.width(width).fillMaxHeight()) } }
            }
            when {
                columns.isEmpty() -> Empty(app, { adding = true }, { reusing = true }, { app.settingsOpen = true })
                wide -> WideLayout(app, bodies, { adding = true }, { app.settingsOpen = true }, { menu = it })
                else -> PhoneLayout(app, bodies) { menu = it }
            }
        }
    }

    columns.find { it.id == menu }?.let { c ->
        ColumnMenu(app, c, app.workspace.profileOf(c)?.name ?: "", { menu = null }, { adding = true }, { app.settingsOpen = true })
    }
    app.sheet?.let { s ->
        ModalBottomSheet({ app.sheet = null }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
                // Chiact とくるっぷでは、投稿者が分からないと、ID の代わりにサイトの名前が入っている
                if (s.post.site !in setOf(SiteId.Chiact, SiteId.Crepu) || s.post.account != s.post.site.id) Text("@${s.post.account}", Modifier.padding(horizontal = 24.dp, vertical = 8.dp), color = p.textMuted, fontSize = 13.sp)
                s.actions.forEach { a ->
                    val count = (a as? PostAction.Save)?.media?.size ?: 0
                    val usable = a !is PostAction.Unavailable
                    Row(Modifier.fillMaxWidth().clickable(usable) { app.run(a) }.padding(horizontal = 24.dp, vertical = 16.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                        GlyphIcon(glyphOf(a), null, Modifier.size(20.dp), if (usable) p.accent else p.textMuted)
                        Text(if (count > 1) tr("${a.label}（$count 枚）", "${a.label} ($count)") else a.label, color = if (usable) p.text else p.textMuted)
                    }
                }
            }
        }
    }
    app.selecting?.let { text ->
        AlertDialog(
            { app.selecting = null },
            text = { SelectionContainer(Modifier.verticalScroll(rememberScrollState())) { Text(text, color = p.text, fontSize = 16.sp, lineHeight = 26.sp) } },
            confirmButton = { PlainButton({ app.selecting = null }) { Text(tr("閉じる", "Close")) } },
        )
    }
    if (adding || reusing) AddToSet(app, app.workspace.currentSet, startNew = adding) { adding = false; reusing = false }
    when (val open = app.pendingOpen) {
        is PendingOpen.NoColumn -> AddColumnSheet(app, open.link) { app.pendingOpen = null }
        is PendingOpen.Choose -> ChooseColumnSheet(app, open.link) { app.pendingOpen = null }
        null -> Unit
    }
    app.drafts.firstOrNull()?.let { open ->
        val name = app.workspace.columns.find { it.id == open.columnId }?.let { c -> c.site.label + app.workspace.profileOf(c)?.name.orEmpty().let { tr("「$it」", " “$it”") } }.orEmpty()
        AlertDialog(
            { app.answerDraft(open, discard = false) }, title = { Text(tr("入力中の文章があります", "You have unsent text")) },
            text = { Text(tr("${name}で別のページを開くと消えます。", "Opening another page in $name will discard it.")) },
            confirmButton = { Button({ app.answerDraft(open, discard = true) }) { Text(tr("開く", "Open")) } },
            dismissButton = { PlainButton({ app.answerDraft(open, discard = false) }) { Text(tr("キャンセル", "Cancel")) } },
        )
    }
    if (app.searchOpen) SearchSheet(app) { app.searchOpen = false }
    app.pendingImport?.let { picked ->
        val hidden = app.workspace.kept.columns.size
        AlertDialog(
            { app.pendingImport = null }, title = { Text(tr("カラムと設定を入れ替えますか？", "Replace your columns and settings?")) },
            text = {
                val closes = app.workspace.columns.size + hidden
                val ofWhich = if (hidden > 0) tr("（このバージョンでは開けない $hidden カラムを含む）", " (including $hidden this version can’t open)") else ""
                Text(tr("今の $closes カラム${ofWhich}を閉じて、ファイルの ${picked.opens} カラムを開きます。入力中の文章があれば消えます。", "This closes your ${plural(closes, "column")}$ofWhich and opens ${picked.opens} from the file. Any unsent text will be lost."))
            },
            confirmButton = { DangerButton({ app.pendingImport = null; if (app.dispatch(Command.Import(picked.file))) app.settingsOpen = false }) { Text(tr("入れ替える", "Replace")) } },
            dismissButton = { PlainButton({ app.pendingImport = null }) { Text(tr("キャンセル", "Cancel")) } },
        )
    }
    UpdateDialogs(app, busy = adding || reusing || app.settingsOpen || app.readLaterOpen || app.searchOpen || menu != null || app.pendingImport != null)
    if (app.readLaterOpen) ReadLaterScreen(app, app::closeReadLater)
    if (app.settingsOpen) SettingsScreen(app) { app.settingsOpen = false }
    // 設定の中で起きたことも見えるように、設定より後に描く
    Box(Modifier.fillMaxSize()) {
        app.message?.let { text ->
            SwipeAway(text, { app.message = null }, Modifier.align(Alignment.TopCenter).safeDrawingPadding().padding(12.dp)) {
                Snackbar(action = { TextButton({ app.message = null }) { Text(tr("閉じる", "Close"), color = p.surface) } }, content = { Text(text) })
            }
        }
    }
    app.fullscreen?.let { (view, _) ->
        BackHandler { app.closeFullscreen() }
        AndroidView({ view }, Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.Black))
    }
}

private fun glyphOf(action: PostAction): Glyph = when (action) {
    is PostAction.CopyUrl -> Glyph.Link
    is PostAction.ReadLater -> Glyph.Bookmark
    is PostAction.CopyText -> Glyph.Copy
    is PostAction.SelectText -> Glyph.SelectText
    is PostAction.Unavailable -> Glyph.Images
    is PostAction.Save -> when {
        action.media.first().kind == MediaKind.Video -> Glyph.Video
        action.media.size > 1 -> Glyph.Images
        else -> Glyph.Image
    }
}

/** URL を開くカラムを選ぶ */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ChooseColumnSheet(app: AppState, link: PostLink, onClose: () -> Unit) {
    val p = LocalPalette.current
    val mine = app.columnsOf(link.site)
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
            Text(tr("開くカラム", "Open in"), Modifier.padding(horizontal = 24.dp, vertical = 8.dp), fontWeight = FontWeight.Bold, fontSize = 18.sp)
            mine.forEach { c ->
                Row(Modifier.fillMaxWidth().clickable { app.openChecked(c, link) }.heightIn(min = 64.dp).padding(horizontal = 24.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                    SiteMark(c, 36.dp)
                    Column(Modifier.weight(1f)) {
                        Text(app.workspace.profileOf(c)?.name ?: "", fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        // 同じアカウントのカラムは名前で見分けられないので、いまのページを添える
                        if (mine.count { it.profile == c.profile } > 1) Text(c.url.removePrefix("https://").removeSuffix("/"), color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

@Composable
private fun Empty(app: AppState, onAdd: () -> Unit, onReuse: () -> Unit, onSettings: () -> Unit) = Column(Modifier.fillMaxSize()) {
    SetTabs(app)
    Column(Modifier.fillMaxSize(), Arrangement.spacedBy(20.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(8.dp), maxItemsInEachRow = 5) { SiteId.entries.forEach { SiteMark(it, 40.dp) } }
    Button(onAdd) { GlyphLabel(Glyph.Plus, tr("カラムを追加", "Add column")) }
    if (app.workspace.reusable(app.workspace.currentSet).isNotEmpty()) SoftButton(onReuse) { Text(tr("登録済みから選ぶ", "Choose existing")) }
    // カラムが無いとメニューも無いので、ここに出す
    if (app.workspace.sets.size > 1) SoftButton(onSettings, glyph = Glyph.Settings) { Text(tr("設定", "Settings")) } else SoftButton({ app.pickImport() }) { Text(tr("設定ファイルを読み込む", "Import settings file")) }
    if (app.readLater.posts.isNotEmpty()) SoftButton({ app.openReadLater() }, glyph = Glyph.Bookmark) { Text(tr("あとで見る", "Saved for later")) }
    UpdateItem(app, Modifier.padding(horizontal = 24.dp))
    UpdateProgress(app)
    }
}

/** スマホの縦向き。1 カラムを全面に出し、上のツールバーで切り替える */
@Composable
private fun PhoneLayout(app: AppState, bodies: Bodies, onMenu: (String) -> Unit) {
    val columns = app.workspace.shown
    val current = columns.find { it.id == app.currentId } ?: return
    Column(Modifier.fillMaxSize()) {
        AnimatedVisibility(!app.barHidden || outsideHost(current.site, app.host(current).state.url) != null) {
            Column {
                SetTabs(app, Modifier.background(LocalPalette.current.surface))
                PhoneBar(app, current) { onMenu(current.id) }
            }
        }
        NoticeBar(app.host(current))
        val at = columns.indexOf(current)
        // 指が動くたびに全体を組み直さないように、出し入れが変わるときだけ読む
        val side by remember { derivedStateOf { sign(app.drag).toInt() } }
        Box(Modifier.fillMaxSize().clipToBounds()) {
            // 触った合図は一番上のカラムにだけ届くので、見せるカラムを一番上に置く
            columns.forEachIndexed { i, c ->
                val place = i - at
                val on = place == 0 || (place == 1 && side < 0) || (place == -1 && side > 0)
                key(c.id) {
                    bodies(c)(on, Modifier.fillMaxSize().zIndex(if (place == 0) 2f else if (on) 1f else 0f).graphicsLayer { translationX = if (on) app.drag + place * size.width else 0f })
                }
            }
        }
    }
    BackHandler(app.host(current).state.canGoBack) { app.host(current).back() }
}

@Composable
private fun PhoneBar(app: AppState, current: Column, onMenu: () -> Unit) {
    val columns = app.workspace.shown
    val p = LocalPalette.current
    var list by remember { mutableStateOf(false) }
    val swipe = with(LocalDensity.current) { 48.dp.toPx() }
    BoxWithConstraints(
        Modifier.fillMaxWidth().height(56.dp).background(p.surface).pointerInput(Unit) {
            var dx = 0f
            detectHorizontalDragGestures({ dx = 0f }, { if (dx <= -swipe) app.step(1) else if (dx >= swipe) app.step(-1) }) { _, d -> dx += d }
        },
    ) {
        // 名前と「…」に場所を残し、入る数だけ並べる。いまのカラムは必ず入れる
        val room = ((maxWidth - if (app.updater.state.busy) 216.dp else 168.dp) / 44.dp).toInt().coerceAtLeast(1)
        val at = columns.indexOf(current)
        val start = if (columns.size <= room) 0 else at.coerceIn(0, columns.size - room).let { if (at < room) 0 else at - room + 1 }
        val shown = columns.drop(start).take(room)
        val hidden = columns - shown.toSet()
        Row(Modifier.fillMaxSize().padding(start = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            shown.forEach { c -> Tab(app, c, c.id == current.id) { app.show(c.id) } }
            if (hidden.isNotEmpty()) {
                Box {
                    val unread = hidden.any { app.host(it).state.newItems > 0 }
                    TextButton({ list = true }) { Text("+${hidden.size}", fontWeight = if (unread) FontWeight.Bold else FontWeight.Normal, color = if (unread) p.accent else p.textMuted) }
                    DropdownMenu(list, { list = false }) {
                        columns.forEach { c ->
                            val n = app.host(c).state.newItems
                            DropdownMenuItem({ Text((app.workspace.profileOf(c)?.name ?: "") + if (n > 0) tr("（$n）", " ($n)") else "") }, { list = false; app.show(c.id) }, leadingIcon = { SiteMark(c, 28.dp) })
                        }
                    }
                }
            }
            HeaderName(app.workspace.profileOf(current)?.name ?: "", app.host(current), Modifier.weight(1f).padding(horizontal = 8.dp))
            Badge(current.site, app.host(current).state.newItems)
            UpdateProgress(app)
            IconButton(onMenu) { UpdateDotIcon(app, Glyph.More, tr("メニュー", "Menu")) }
        }
    }
}

@Composable
private fun Tab(app: AppState, c: Column, selected: Boolean, onClick: () -> Unit) {
    val p = LocalPalette.current
    // 選んでいる印の枠を、アイコンの形に合わせる
    val shape = if (c.icon != null) RoundedCornerShape(percent = 26) else CircleShape
    val name = app.workspace.profileOf(c)?.name ?: c.site.label
    Box(
        Modifier.size(44.dp).clip(shape).background(if (selected) p.accent else p.surface).clickable(onClick = onClick).semantics { contentDescription = "${c.site.label} $name" },
        Alignment.Center,
    ) {
        Box(Modifier.size(38.dp).background(p.surface, shape), Alignment.Center) {
            SiteMark(c, 34.dp, unread = !selected && app.host(c).state.newItems > 0)
        }
    }
}

@Composable
private fun Badge(site: SiteId, count: Int) {
    if (count <= 0) return
    val p = LocalPalette.current
    Text(site.newsBadge(count), Modifier.clip(RoundedCornerShape(10.dp)).background(p.accent).padding(horizontal = 8.dp, vertical = 2.dp), color = p.surface, fontSize = 12.sp, fontWeight = FontWeight.Bold)
}

@Composable
private fun ActionButton(action: MainAction, icon: @Composable (MainAction) -> Unit = { GlyphIcon(it.glyph, it.label, tint = it.color) }, onClick: () -> Unit) =
    IconButton(onClick, Modifier.size(48.dp), colors = IconButtonDefaults.iconButtonColors(action.background)) { icon(action) }

/** タブレットと横向き。左にサイドバー、右にカラムを並べる */
@Composable
private fun WideLayout(app: AppState, bodies: Bodies, onAdd: () -> Unit, onSettings: () -> Unit, onMenu: (String) -> Unit) {
    val columns = app.workspace.shown
    val scroll = rememberScrollState()
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.width(SIDEBAR).fillMaxHeight().verticalScroll(rememberScrollState()).padding(vertical = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
            columns.forEach { c ->
                IconButton({ app.show(c.id) }, Modifier.size(48.dp)) {
                    SiteMark(c, 40.dp, Modifier.semantics { contentDescription = "${c.site.label} ${app.workspace.profileOf(c)?.name}" }, app.host(c).state.newItems > 0)
                }
            }
            UpdateProgress(app)
            IconButton(onAdd, Modifier.size(48.dp), colors = IconButtonDefaults.iconButtonColors(LocalPalette.current.accent)) { GlyphIcon(Glyph.Plus, tr("カラムを追加", "Add column"), tint = LocalPalette.current.surface) }
            if (app.searchable.isNotEmpty()) ActionButton(MainAction.Search) { app.searchOpen = true }
            ActionButton(MainAction.OpenCopied) { app.openCopied() }
            ActionButton(MainAction.ReadLater) { app.openReadLater() }
            ActionButton(MainAction.Settings, { UpdateDotIcon(app, it.glyph, it.label, it.color) }, onSettings)
        }
        Column {
            SetTabs(app)
            WideColumns(app, bodies, scroll, onMenu)
        }
    }
}

@Composable
private fun WideColumns(app: AppState, bodies: Bodies, scroll: ScrollState, onMenu: (String) -> Unit) {
    val p = LocalPalette.current
    val columns = app.workspace.shown
    BoxWithConstraints(Modifier.fillMaxSize().padding(top = GAP, end = GAP, bottom = GAP)) {
    val width = fittedWidth(maxWidth, columns.size)
    val step = with(LocalDensity.current) { (width + GAP).toPx() }
    // 選んだときと、画面の幅が変わったときに、いまのカラムを見せる
    SideEffect { app.overflowing = scroll.maxValue in 1 until Int.MAX_VALUE }
    LaunchedEffect(app.nudge) { if (app.nudge.second != 0) scroll.animateScrollTo(((scroll.value / step).roundToInt() + app.nudge.second).coerceAtLeast(0).let { (it * step).toInt() }) }
    LaunchedEffect(app.reveal, width) { scroll.animateScrollTo((columns.indexOfFirst { it.id == app.currentId }.coerceAtLeast(0) * step).toInt()) }
    val touch = LocalViewConfiguration.current
    val firm = with(LocalDensity.current) { DragAxis.SIDEWAYS.dp.toPx() }.let { remember(touch, it) { FirmTouch(touch, it) } }
    CompositionLocalProvider(LocalViewConfiguration provides firm) {
    Row(Modifier.fillMaxSize().horizontalScroll(scroll), Arrangement.spacedBy(GAP)) {
        columns.forEachIndexed { i, c ->
            key(c.id) { CompositionLocalProvider(LocalViewConfiguration provides touch) {
                val host = app.host(c)
                val othersScroll = { app.workspace.shown.any { it.id != c.id && app.host(it).scrollsVertically } }
                Column(Modifier.width(width).fillMaxHeight().skippedOffScreen(i, step, scroll).clip(RoundedCornerShape(10.dp)).background(p.surface)) {
                    Row(Modifier.fillMaxWidth().height(44.dp).ignoreDragsWhile(c.id, othersScroll).padding(start = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                        SiteMark(c, 26.dp)
                        HeaderName(app.workspace.profileOf(c)?.name ?: "", host, Modifier.weight(1f))
                        Badge(c.site, host.state.newItems)
                        IconButton({ onMenu(c.id) }) { GlyphIcon(Glyph.More, tr("メニュー", "Menu")) }
                    }
                    NoticeBar(host)
                    bodies(c)(true, Modifier.fillMaxSize().leaveVerticalDragsTo(host, othersScroll))
                }
            } }
        }
    }
    }
    }
}

/**
 * 横に動いている間、画面の外のカラムを描かない。描くと、1 コマごとに全カラムのページを描き直す。
 * 止まっている間は描く。描かれないページは `requestAnimationFrame` が毎秒 4 回ほどに減り、更新や新着の確認に響くおそれがある
 */
@Composable
private fun Modifier.skippedOffScreen(index: Int, step: Float, scroll: ScrollState): Modifier {
    val seen by remember(index, step, scroll) {
        derivedStateOf {
            val left = index * step - scroll.value
            val ahead = step / 2 // 速く動かしても間に合うように、見える少し前から描く
            !scroll.isScrollInProgress || (left < scroll.viewportSize + ahead && left + step > -ahead)
        }
    }
    return drawWithContent { if (seen) drawContent() }
}

/** 指がはっきり動くまで、スクロールを始めない */
private class FirmTouch(base: ViewConfiguration, override val touchSlop: Float) : ViewConfiguration by base

/**
 * 縦に動き始めた指は、離すまでサイトに任せる。カラムの列より先に決めるため、`Initial` で見る。
 * ほかのカラムが縦に動いている間（`othersScroll`）に触れた指では、そのあと止まっても、離すまでカラムの列を動かさない
 */
private fun Modifier.leaveVerticalDragsTo(host: ColumnHost, othersScroll: () -> Boolean) = pointerInput(host) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val busy = othersScroll()
        when (awaitAxis(down)) {
            DragAxis.Vertical -> host.dragVertically()
            DragAxis.Sideways -> if (busy || othersScroll()) host.leaveTouchToSite()
            DragAxis.Undecided -> Unit
        }
    }
}

/** カラムの名前の行。ほかのカラムが縦に動いている間に触れた指では、カラムの列を動かさない */
private fun Modifier.ignoreDragsWhile(key: String, othersScroll: () -> Boolean) = pointerInput(key) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val busy = othersScroll()
        if (awaitAxis(down) == DragAxis.Undecided || !(busy || othersScroll())) return@awaitEachGesture
        do {
            currentEvent.changes.forEach { it.consume() }
        } while (awaitPointerEvent(PointerEventPass.Initial).changes.any { it.pressed })
    }
}

/** 指の動きの向きが決まるまで待つ。決まる前に離れたら `Undecided` */
private suspend fun AwaitPointerEventScope.awaitAxis(down: PointerInputChange): DragAxis {
    while (true) {
        val now = awaitPointerEvent(PointerEventPass.Initial).changes.find { it.id == down.id && it.pressed } ?: return DragAxis.Undecided
        val moved = now.position - down.position
        val axis = DragAxis.of(moved.x.toDp().value, moved.y.toDp().value)
        if (axis != DragAxis.Undecided) return axis
    }
}
