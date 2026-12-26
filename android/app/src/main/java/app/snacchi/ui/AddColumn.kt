package app.snacchi.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.snacchi.AppState
import app.snacchi.site.PostLink
import app.snacchi.workspace.SiteId

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddColumnSheet(app: AppState, link: PostLink? = null, onClose: () -> Unit) {
    val p = LocalPalette.current
    var site by rememberSaveable { mutableStateOf(link?.site ?: SiteId.X) }
    val mine = app.workspace.profiles.filter { it.site == site }
    var picked by remember(site) { mutableStateOf(mine.firstOrNull()?.id) } // null は新しいプロファイル
    var name by rememberSaveable(site) { mutableStateOf("") }

    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.imePadding().padding(horizontal = 24.dp).padding(bottom = 24.dp), Arrangement.spacedBy(12.dp)) {
            Text("カラムを追加", fontWeight = FontWeight.Bold, fontSize = 18.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
            Text("プロファイル（アカウント）", color = p.textMuted, fontSize = 13.sp)
            (mine.map { it.id to it.name } + (null to "新しいプロファイル")).forEach { (id, label) ->
                Row(Modifier.fillMaxWidth().selectable(picked == id, role = Role.RadioButton) { picked = id }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                    RadioButton(picked == id, null)
                    Text(label, Modifier.padding(start = 12.dp))
                }
            }
            if (picked == null) OutlinedTextField(name, { name = it }, Modifier.fillMaxWidth(), placeholder = { Text("名前（例：仕事用）") }, singleLine = true)
            Button(
                {
                    if (app.addColumn(site, picked, name.takeIf { picked == null })) {
                        onClose()
                        // 途中で別のサイトを選び直したら、その URL は開かない
                        if (link != null && link.site == site) app.openIn(app.workspace.columns.last().id, link)
                    }
                },
                Modifier.fillMaxWidth(), enabled = picked != null || name.isNotBlank(),
            ) { Text("カラムを追加") }
        }
    }
}
