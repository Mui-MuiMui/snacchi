package app.snacchi.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.site.PostLink
import app.snacchi.site.WebAddress
import app.snacchi.tr
import app.snacchi.workspace.ColumnSet
import app.snacchi.workspace.Reusable
import app.snacchi.workspace.SharedProfile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.freeName

/** `set` は足す先で、なければ今のセット。`onReuse` があれば、登録済みから選ぶ画面に切り替えられる */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun AddColumnSheet(app: AppState, link: PostLink? = null, set: String? = null, onReuse: (() -> Unit)? = null, onClose: () -> Unit) {
    val p = LocalPalette.current
    var site by rememberSaveable { mutableStateOf(link?.site ?: SiteId.X) }
    val mine = app.workspace.profiles.filter { it.site == site }
    val fromPc = app.pcProfiles.filter { it.site == site }
    var picked by remember(site) { mutableStateOf(if (site == SiteId.Web) null else mine.firstOrNull()?.id ?: fromPc.firstOrNull()?.key) } // null は新しいプロファイル。Web は、別のサイトのログインに混ぜない
    var name by rememberSaveable(site) { mutableStateOf("") }
    var address by rememberSaveable { mutableStateOf("") }
    var badAddress by remember { mutableStateOf(false) }
    // 入れた URL が対応サイトのものなら、そのサイトのカラムとして追加し直す
    var found by remember { mutableStateOf(link) }
    val web = site == SiteId.Web
    val finish = { url: String?, fallback: String ->
        val newName = if (picked == null) name.ifBlank { app.workspace.freeName(site, fallback) } else null
        val shared = fromPc.find { it.key == picked }
        if (if (shared != null) app.addFromPc(shared, set) else app.addColumn(site, picked, newName, url, set)) {
            onClose()
            // 途中で別のサイトを選び直したら、その URL は開かない
            found?.takeIf { it.site == site }?.let { app.openIn(app.workspace.columns.last().id, it) }
        }
    }

    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.imePadding().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(tr("カラムを追加", "Add column"), Modifier.weight(1f), fontWeight = FontWeight.Bold, fontSize = 18.sp)
                if (onReuse != null && found == null) TextButton(onReuse) { Text(tr("登録済みから選ぶ", "Choose existing")) }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), maxItemsInEachRow = 3) {
                SiteId.entries.forEach { s ->
                    val on = s == site
                    Column(
                        Modifier.weight(1f).clip(RoundedCornerShape(10.dp))
                            .border(if (on) 2.dp else 1.dp, if (on) p.accent else p.border, RoundedCornerShape(10.dp))
                            .selectable(on, role = Role.RadioButton) { site = s }.padding(vertical = 14.dp),
                        Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally,
                    ) {
                        SiteMark(s, 36.dp)
                        Text(s.label, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal)
                    }
                }
            }
            if (web) {
                OutlinedTextField(
                    address, { address = it; badAddress = false }, Modifier.fillMaxWidth(), label = { Text("URL") }, placeholder = { Text("https://") }, singleLine = true,
                    isError = badAddress, supportingText = if (badAddress) ({ Text(tr("開けない URL です", "This URL can’t be opened")) }) else null,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false),
                )
            }
            Text(tr("プロファイル（アカウント）", "Profile (account)"), color = p.textMuted, fontSize = 13.sp)
            val choices = mine.map { Triple(it.id, it.name, null) } + fromPc.map { Triple(it.key, it.name, tr("PC にあります", "On your PC")) } + Triple(null, tr("新しいプロファイル", "New profile"), null)
            choices.forEach { (id, label, note) ->
                Row(Modifier.fillMaxWidth().selectable(picked == id, role = Role.RadioButton) { picked = id }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    RadioButton(picked == id, null)
                    Text(label, Modifier.padding(start = 12.dp).weight(1f, fill = false))
                    if (note != null) Text(note, Modifier.padding(start = 12.dp), color = p.textMuted, fontSize = 12.sp)
                }
            }
            if (picked == null) OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), placeholder = { Text(if (web) tr("名前（省略可）", "Name (optional)") else tr("名前（例：仕事用）", "Name (e.g. Work)")) }, singleLine = true)
            Button(
                {
                    if (!web) finish(null, "") else when (val a = WebAddress.parse(address)) {
                        WebAddress.Invalid -> badAddress = true
                        is WebAddress.Supported -> { found = a.link; site = a.link.site }
                        is WebAddress.Web -> finish(a.url, a.host)
                    }
                },
                Modifier.fillMaxWidth(), enabled = if (web) address.isNotBlank() else picked != null || name.isNotBlank(),
            ) { Text(tr("カラムを追加", "Add column")) }
        }
    }
}

/**
 * セットにカラムを足す。ほかのセットのカラム、カラムを閉じたプロファイル、PC にあるプロファイルがあれば、先にそこから選べるようにする。
 * ログインが要るのは、PC にあるものだけ
 */
@Composable
fun AddToSet(app: AppState, set: String, startNew: Boolean = false, onClose: () -> Unit) {
    val groups = app.workspace.reusable(set)
    val fromPc = app.pcProfiles
    val none = groups.isEmpty() && fromPc.isEmpty()
    var new by rememberSaveable { mutableStateOf(startNew || none) }
    if (new) AddColumnSheet(app, set = set, onReuse = if (none) null else ({ new = false }), onClose = onClose)
    else ReuseSheet(app, set, groups, fromPc, { new = true }, onClose)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReuseSheet(app: AppState, set: String, groups: List<Pair<ColumnSet?, List<Reusable>>>, fromPc: List<SharedProfile>, onNew: () -> Unit, onClose: () -> Unit) {
    val p = LocalPalette.current
    val ws = app.workspace
    var picked by remember { mutableStateOf(emptySet<String>()) }
    val here = ws.columns.filter { it.set == set }.map { it.profile }.toSet()
    val name = ws.sets.find { it.id == set }?.name ?: return
    val chosen = groups.flatMap { it.second }.filter { it.key in picked }
    val chosenFromPc = fromPc.filter { it.key in picked }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            Text(if (ws.sets.size > 1) tr("「$name」にカラムを追加", "Add columns to “$name”") else tr("カラムを追加", "Add columns"), fontWeight = FontWeight.Bold, fontSize = 18.sp)
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                @Composable
                fun Heading(text: String) = Text(text, Modifier.padding(top = 8.dp), color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                @Composable
                fun Choice(key: String, content: @Composable RowScope.() -> Unit) {
                    val on = key in picked
                    Row(Modifier.fillMaxWidth().toggleable(on, role = Role.Checkbox) { picked = if (on) picked - key else picked + key }.heightIn(min = 56.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        Checkbox(on, null)
                        content()
                    }
                }
                groups.forEach { (from, items) ->
                    Heading(from?.name ?: tr("カラムのないプロファイル", "Profiles with no columns"))
                    items.forEach { r ->
                        Choice(r.key) {
                            if (r.column != null) SiteMark(r.column, 32.dp) else SiteMark(r.profile.site, 32.dp)
                            ColumnText(r.profile.name, r.column?.let { app.host(it).state.url }, Modifier.weight(1f))
                            if (r.profile.id in here) Text(tr("このセットにもあります", "Also in this set"), color = p.textMuted, fontSize = 12.sp)
                        }
                    }
                }
                if (fromPc.isNotEmpty()) Heading(tr("PC にあるプロファイル", "Profiles on your PC"))
                fromPc.forEach { r ->
                    Choice(r.key) {
                        SiteMark(r.site, r.icon, 32.dp)
                        ColumnText(r.name, null, Modifier.weight(1f))
                        Text(tr("ログインが必要です", "Login required"), color = p.textMuted, fontSize = 12.sp)
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                OutlinedButton(onNew, Modifier.weight(1f)) { Text(tr("新しいカラム", "New column")) }
                Button({ app.addReused(chosen, chosenFromPc, set); onClose() }, Modifier.weight(1f), enabled = chosen.isNotEmpty() || chosenFromPc.isNotEmpty()) { Text(tr("追加", "Add")) }
            }
        }
    }
}

/** プロファイル名と、同じアカウントのカラムを見分けるための、いまのページ */
@Composable
fun ColumnText(name: String, url: String?, modifier: Modifier = Modifier) = Column(modifier) {
    Text(name, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    if (url != null) Text(shortUrl(url), color = LocalPalette.current.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
}
