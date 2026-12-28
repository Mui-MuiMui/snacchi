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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.tr

/** 言葉を 1 回入れて、選んだサイトの検索のページを、それぞれのカラムで開く。同じサイトで開くのは 1 カラムだけ */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SearchSheet(app: AppState, onClose: () -> Unit) {
    val p = LocalPalette.current
    var query by rememberSaveable { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    val sites = app.searchable.groupBy { it.site }
    // 選んだことがなければ、検索に使っているカラムを優先する
    val picked = sites.mapValues { (site, mine) -> mine.find { it.id == app.searchPicked[site] } ?: mine.find { site.isSearchPage(it.url) } ?: mine.first() }
    val targets = picked.filterKeys { it !in app.searchOff }.values.toList()
    val ready = query.isNotBlank() && targets.isNotEmpty()
    val submit = { if (ready) app.search(query, targets) }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        LaunchedEffect(Unit) { focus.requestFocus() }
        Column(Modifier.imePadding().padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            OutlinedTextField(
                query, { query = it }, Modifier.fillMaxWidth().focusRequester(focus), label = { Text(tr("まとめて検索", "Search sites")) }, singleLine = true,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { submit() }),
            )
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                sites.forEach { (site, mine) ->
                    val on = site !in app.searchOff
                    Row(
                        Modifier.fillMaxWidth().toggleable(on, role = Role.Checkbox) { app.searchOff = if (it) app.searchOff - site else app.searchOff + site }.heightIn(min = 48.dp),
                        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
                    ) {
                        Checkbox(on, null)
                        SiteMark(site, 28.dp)
                        Text(site.label, fontWeight = FontWeight.Bold)
                    }
                    if (on && mine.size > 1) mine.forEach { c ->
                        Row(
                            Modifier.fillMaxWidth().selectable(c == picked[site], role = Role.RadioButton) { app.searchPicked += site to c.id }.heightIn(min = 48.dp).padding(start = 36.dp),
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
            Button({ submit() }, Modifier.fillMaxWidth(), enabled = ready) { Text(tr("検索", "Search")) }
        }
    }
}
