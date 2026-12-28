package app.snacchi.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.SiteChoice
import app.snacchi.tr
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.postLength
import app.snacchi.workspace.Column as SiteColumn

/** 言葉を 1 回入れて、選んだサイトの検索のページを、それぞれのカラムで開く。同じサイトで開くのは 1 カラムだけ */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SearchSheet(app: AppState, onClose: () -> Unit) {
    var query by rememberSaveable { mutableStateOf("") }
    val picked = app.searchable.picked(app.searchChoice) { it.site.isSearchPage(it.url) } // 検索に使っているカラムを優先する
    val targets = picked.filterKeys { it !in app.searchChoice.off }.values.toList()
    val ready = query.isNotBlank() && targets.isNotEmpty()
    val submit = { if (ready) app.search(query, targets) }
    SitesSheet(tr("検索", "Search"), ready, submit, onClose, { focused ->
        OutlinedTextField(
            query, { query = it }, focused, label = { Text(tr("まとめて検索", "Search sites")) }, singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { submit() }),
        )
    }) { SitePicker(app, app.searchable, picked, app.searchChoice, { app.searchChoice = it }) {} }
}

/** 文を 1 回書いて、選んだサイトの投稿欄に入れる。投稿のボタンは、サイトで利用者が押す */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ComposeSheet(app: AppState, onClose: () -> Unit) {
    val p = LocalPalette.current
    // 前の文が残っていれば、すぐ書き直せるように選んでおく
    var text by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue(app.composeText, TextRange(0, app.composeText.length))) }
    val picked = app.postable.picked(app.composeChoice)
    val targets = picked.filterKeys { it !in app.composeChoice.off }.values.toList()
    SitesSheet(tr("投稿欄に入力", "Fill in"), text.text.isNotBlank() && targets.isNotEmpty(), { app.compose(text.text, targets) }, onClose, { focused ->
        OutlinedTextField(text, { text = it; app.composeText = it.text }, focused, label = { Text(tr("まとめて入力", "Write a post")) }, minLines = 4, maxLines = 6)
    }) {
        SitePicker(app, app.postable, picked, app.composeChoice, { app.composeChoice = it }, accounts = true) { site ->
            val length = postLength(site, text.text.trim())
            val over = length != null && length.used > length.max
            Text(if (length != null) "${length.used} / ${length.max}" else tr("コピーのみ", "Copy only"), color = if (over) p.danger else p.textMuted, fontSize = 13.sp, fontWeight = if (over) FontWeight.Bold else FontWeight.Normal)
        }
    }
}

/** サイトごとに使うカラム。選んだことがなければ `prefer` のもの、なければ先頭 */
private fun List<SiteColumn>.picked(choice: SiteChoice, prefer: (SiteColumn) -> Boolean = { false }): Map<SiteId, SiteColumn> =
    groupBy { it.site }.mapValues { (site, mine) -> mine.find { it.id == choice.picked[site] } ?: mine.find(prefer) ?: mine.first() }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SitesSheet(action: String, ready: Boolean, onSubmit: () -> Unit, onClose: () -> Unit, field: @Composable (Modifier) -> Unit, sites: @Composable () -> Unit) {
    val focus = remember { FocusRequester() }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        LaunchedEffect(Unit) { focus.requestFocus() }
        Column(Modifier.imePadding().padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            field(Modifier.fillMaxWidth().focusRequester(focus))
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) { sites() }
            Button(onSubmit, Modifier.fillMaxWidth(), enabled = ready) { Text(action) }
        }
    }
}

/** サイトと、サイトごとに 1 つのカラムを選ぶ。`accounts` は、選ぶカラムが 1 つしかなくても、アカウントが分かるようにプロファイルの名前を出すか */
@Composable
private fun SitePicker(app: AppState, columns: List<SiteColumn>, picked: Map<SiteId, SiteColumn>, choice: SiteChoice, onChange: (SiteChoice) -> Unit, accounts: Boolean = false, detail: @Composable (SiteId) -> Unit) {
    val p = LocalPalette.current
    columns.groupBy { it.site }.forEach { (site, mine) ->
        val on = site !in choice.off
        Row(
            Modifier.fillMaxWidth().toggleable(on, role = Role.Checkbox) { onChange(choice.copy(off = if (it) choice.off - site else choice.off + site)) }.heightIn(min = 48.dp),
            Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
        ) {
            Checkbox(on, null)
            SiteMark(site, 28.dp)
            Column(Modifier.weight(1f)) {
                Text(site.label, fontWeight = FontWeight.Bold)
                if (accounts && mine.size == 1) Text(app.workspace.profileOf(mine[0])?.name ?: "", color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            detail(site)
        }
        if (on && mine.size > 1) mine.forEach { c ->
            Row(
                Modifier.fillMaxWidth().selectable(c == picked[site], role = Role.RadioButton) { onChange(choice.copy(picked = choice.picked + (site to c.id))) }.heightIn(min = 48.dp).padding(start = 36.dp),
                Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
            ) {
                RadioButton(c == picked[site], null)
                Column {
                    Text(app.workspace.profileOf(c)?.name ?: "", maxLines = 1, overflow = TextOverflow.Ellipsis)
                    // 同じアカウントのカラムは名前で見分けられないので、いまのページを添える
                    if (mine.count { it.profile == c.profile } > 1) Text(shortUrl(c.url), color = p.textMuted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}
