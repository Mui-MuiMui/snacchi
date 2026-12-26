package app.snacchi.ui

import android.provider.DocumentsContract
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.net.toUri
import app.snacchi.AppState
import app.snacchi.BuildConfig
import app.snacchi.media.FilenameVars
import app.snacchi.media.TemplateException
import app.snacchi.media.renderFilename
import app.snacchi.workspace.Command
import app.snacchi.workspace.Profile
import app.snacchi.workspace.QuietHours
import app.snacchi.workspace.Settings
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Theme

private val VARS = listOf("{site}", "{account}", "{postId}", "{mediaId}", "{n}", "{date}")
private val SAMPLE = FilenameVars(SiteId.X, "sample_user", "1868000000000000000", "GAbCdEfGhIj", 1, "20261222", "jpg")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(app: AppState, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val p = LocalPalette.current
    val s = app.workspace.settings
    fun update(next: Settings) = app.dispatch(Command.UpdateSettings(next))
    var editing by remember { mutableStateOf<Profile?>(null) }

    // 何もしない入力の受け口。ないと、余白を触ったときに、後ろにあるセットの切り替えなどが押される
    Column(Modifier.fillMaxSize().background(p.bg).pointerInput(Unit) {}.safeDrawingPadding()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClose) { GlyphIcon(Glyph.Back, "戻る") }
            Text("設定", fontWeight = FontWeight.Bold, fontSize = 20.sp)
        }
        Column(Modifier.fillMaxWidth().widthIn(max = 640.dp).align(Alignment.CenterHorizontally).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 32.dp), Arrangement.spacedBy(16.dp)) {
            UpdateItem(app)
            UpdateProgress(app, Modifier.fillMaxWidth())
            Section("保存") {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("保存先", color = p.textMuted, fontSize = 13.sp)
                        Text(folderName(s.saveRoot))
                    }
                    if (s.saveRoot.isNotEmpty()) TextButton({ app.setSaveFolder(null) }) { Text("元に戻す") }
                    OutlinedButton({ app.pickSaveFolder() }) { Text("選択") }
                }
                var template by remember(s.filenameTemplate) { mutableStateOf(s.filenameTemplate) }
                val example = try {
                    renderFilename(template, SAMPLE)
                } catch (_: TemplateException) {
                    null
                }
                OutlinedTextField(
                    template, { template = it }, Modifier.fillMaxWidth(), label = { Text("ファイル名") }, singleLine = true, isError = example == null,
                    supportingText = { Text(example?.let { "${folderName(s.saveRoot)}/$it" } ?: "この形式は使えません") },
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { VARS.forEach { v -> AssistChip({ template += v }, { Text(v) }) } }
                if (template != s.filenameTemplate) Button({ update(s.copy(filenameTemplate = template)) }, enabled = example != null) { Text("変更する") }
            }
            Section("カラムのセット") { SetList(app) }
            Section("プロファイル") {
                app.workspace.profiles.forEach { profile ->
                    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable { editing = profile }.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        SiteMark(profile.site, 28.dp)
                        Text(profile.name, Modifier.weight(1f))
                        GlyphIcon(Glyph.Forward, "編集", Modifier.size(16.dp), p.textMuted)
                    }
                }
            }
            Section("自動更新と通知") {
                QuietHoursRow(s.quietHours) { update(s.copy(quietHours = it)) }
                if (app.workspace.columns.any { it.refreshesXOften(app.workspace.columns) }) RefreshWarning()
                val sets = app.workspace.sets
                val columns = sets.flatMap { s -> app.workspace.columns.filter { it.set == s.id } }
                columns.forEachIndexed { i, c ->
                    HorizontalDivider()
                    if (sets.size > 1 && columns.getOrNull(i - 1)?.set != c.set) Text(sets.first { it.id == c.set }.name, color = p.textMuted, fontSize = 13.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        SiteMark(c, 28.dp)
                        Text(app.workspace.profileOf(c)?.name ?: "", fontWeight = FontWeight.Bold)
                    }
                    RefreshChoices(c) { app.dispatch(Command.SetAutoRefresh(c.id, it)) }
                    NotifySwitch(c) { app.dispatch(Command.SetNotify(c.id, it)) }
                }
            }
            Section("メモリ") {
                Text("見ていないカラムを休止するまで")
                Choices(listOf(60 to "1 分", 300 to "5 分", 900 to "15 分"), s.suspendAfterSecs) { update(s.copy(suspendAfterSecs = it, discardAfterSecs = maxOf(it, s.discardAfterSecs))) }
                Text("休止したカラムを閉じるまで")
                Choices(listOf(900 to "15 分", 1800 to "30 分", 7200 to "2 時間"), s.discardAfterSecs) { update(s.copy(discardAfterSecs = it, suspendAfterSecs = minOf(it, s.suspendAfterSecs))) }
            }
            Section("外観") {
                Choices(listOf(Theme.Light to "ライト", Theme.Dark to "ダーク", Theme.System to "OS に合わせる"), s.theme) { update(s.copy(theme = it)) }
            }
            Section("ほかのアプリのリンク") {
                Text("スマホの設定でサイトを選ぶと、そのサイトの投稿などのリンクを snacchi で開けます。", color = p.textMuted, fontSize = 13.sp)
                OutlinedButton({ app.pickLinks() }) { Text("スマホの設定を開く") }
            }
            Section("カラムと設定のファイル") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton({ app.pickExport() }) { Text("書き出す") }
                    OutlinedButton({ app.pickImport() }) { Text("読み込む") }
                }
            }
            Text("snacchi ${BuildConfig.VERSION_NAME}", color = p.textMuted, fontSize = 12.sp)
        }
    }
    editing?.let { ProfileDialog(app, it) { editing = null } }
}

/** 選んだフォルダの、人が読める名前 */
private fun folderName(saveRoot: String): String {
    if (saveRoot.isEmpty()) return "Pictures/snacchi"
    val id = DocumentsContract.getTreeDocumentId(saveRoot.toUri())
    val path = id.substringAfter(':')
    // primary は本体。それ以外は SD カードなど
    return if (id.startsWith("primary:")) path.ifEmpty { "本体" } else "SD カード/$path".trimEnd('/')
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    val p = LocalPalette.current
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(p.surface).padding(16.dp), Arrangement.spacedBy(10.dp)) {
        Text(title, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        content()
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun <T> Choices(items: List<Pair<T, String>>, current: T, onPick: (T) -> Unit) =
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items.forEach { (v, label) -> FilterChip(v == current, { onPick(v) }, { Text(label) }) }
    }

@Composable
private fun QuietHoursRow(hours: QuietHours, onChange: (QuietHours) -> Unit) {
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text("通知を止める時間帯")
        Switch(hours.on, { onChange(hours.copy(on = it)) })
    }
    if (!hours.on) return
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        TimeButton("開始", hours.startMins) { onChange(hours.copy(startMins = it)) }
        Text("〜")
        TimeButton("終了", hours.endMins) { onChange(hours.copy(endMins = it)) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TimeButton(label: String, mins: Int, onPick: (Int) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    val time = "%d:%02d".format(mins / 60, mins % 60)
    OutlinedButton({ picking = true }, Modifier.semantics { contentDescription = "$label $time" }) { Text(time) }
    if (!picking) return
    val state = rememberTimePickerState(mins / 60, mins % 60, is24Hour = true)
    AlertDialog(
        { picking = false }, title = { Text(label) },
        text = { Box(Modifier.fillMaxWidth(), Alignment.Center) { TimeInput(state) } },
        confirmButton = { TextButton({ picking = false; onPick(state.hour * 60 + state.minute) }) { Text("OK") } },
        dismissButton = { TextButton({ picking = false }) { Text("キャンセル") } },
    )
}

@Composable
private fun ProfileDialog(app: AppState, profile: Profile, onClose: () -> Unit) {
    var name by remember { mutableStateOf(profile.name) }
    var deleting by remember { mutableStateOf(false) }
    val used = app.workspace.columns.count { it.profile == profile.id }
    if (deleting) {
        AlertDialog(
            onClose, title = { Text("「${profile.name}」を削除しますか？") },
            text = { Text("このアカウントのログイン情報が消えます。" + if (used > 0) "使っているカラム $used 個も閉じます。" else "") },
            confirmButton = { TextButton({ app.dispatch(Command.DeleteProfile(profile.id)); onClose() }) { Text("削除", color = LocalPalette.current.danger) } },
            dismissButton = { TextButton(onClose) { Text("キャンセル") } },
        )
    } else {
        AlertDialog(
            onClose, title = { Text("プロファイル") },
            text = { OutlinedTextField(name, { name = it }, label = { Text("名前") }, singleLine = true) },
            confirmButton = { TextButton({ if (app.dispatch(Command.RenameProfile(profile.id, name))) onClose() }, enabled = name.isNotBlank()) { Text("保存") } },
            dismissButton = { TextButton({ deleting = true }) { Text("削除", color = LocalPalette.current.danger) } },
        )
    }
}
