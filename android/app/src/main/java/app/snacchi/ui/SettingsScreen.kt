package app.snacchi.ui

import app.snacchi.workspace.ProfileName
import app.snacchi.workspace.SyncFeature
import app.snacchi.workspace.SyncRow
import app.snacchi.workspace.shared
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.toggleable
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
import app.snacchi.Lang
import app.snacchi.Langs
import app.snacchi.media.FilenameVars
import app.snacchi.media.TemplateException
import app.snacchi.media.renderFilename
import app.snacchi.media.validateTemplate
import app.snacchi.plural
import app.snacchi.tr
import app.snacchi.workspace.Command
import app.snacchi.workspace.Language
import app.snacchi.workspace.Profile
import app.snacchi.workspace.QuietHours
import app.snacchi.workspace.Settings
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Theme
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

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
            IconButton(onClose) { GlyphIcon(Glyph.Back, tr("戻る", "Back")) }
            Text(tr("設定", "Settings"), fontWeight = FontWeight.Bold, fontSize = 20.sp)
        }
        Column(Modifier.fillMaxWidth().widthIn(max = 640.dp).align(Alignment.CenterHorizontally).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 32.dp), Arrangement.spacedBy(16.dp)) {
            UpdateItem(app)
            UpdateCheck(app)
            UpdateProgress(app, Modifier.fillMaxWidth())
            Section(Glyph.Save, tr("保存", "Saving")) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(tr("保存先", "Save to"), color = p.textMuted, fontSize = 13.sp)
                        Text(folderName(s.saveRoot))
                    }
                    if (s.saveRoot.isNotEmpty()) SoftButton({ app.setSaveFolder(null) }) { Text(tr("元に戻す", "Reset")) }
                    SoftButton({ app.pickSaveFolder() }) { Text(tr("選択", "Choose")) }
                }
                var template by remember(s.filenameTemplate) { mutableStateOf(s.filenameTemplate) }
                var problem: String? = null
                val example = try {
                    validateTemplate(template)
                    renderFilename(template, SAMPLE)
                } catch (e: TemplateException) {
                    problem = e.message
                    null
                }
                OutlinedTextField(
                    template, { template = it }, Modifier.fillMaxWidth(), label = { Text(tr("ファイル名", "File name")) }, singleLine = true, isError = example == null,
                    supportingText = { Text(example?.let { "${folderName(s.saveRoot)}/$it" } ?: tr("この形式は使えません：$problem", "This format can’t be used: $problem")) },
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { VARS.forEach { v -> AssistChip({ template += v }, { Text(v) }) } }
                if (template != s.filenameTemplate) Button({ update(s.copy(filenameTemplate = template)) }, enabled = example != null) { Text(tr("変更する", "Apply")) }
            }
            Section(Glyph.Layers, tr("カラムのセット", "Column sets")) { SetList(app) }
            Section(Glyph.Person, tr("プロファイル", "Profiles")) {
                app.workspace.profiles.forEach { profile ->
                    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable { editing = profile }.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        SiteMark(app.workspace.shared(profile), 28.dp)
                        Text(profile.name, Modifier.weight(1f))
                        GlyphIcon(Glyph.Forward, tr("編集", "Edit"), Modifier.size(16.dp), p.textMuted)
                    }
                }
            }
            Section(Glyph.Bell, tr("自動更新と通知", "Auto-refresh and notifications")) {
                QuietHoursRow(s.quietHours) { update(s.copy(quietHours = it)) }
                if (app.workspace.columns.any { it.refreshesOften(app.workspace.columns) }) RefreshWarning()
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
            Section(Glyph.Clock, tr("メモリ", "Memory")) {
                Text(tr("見ていないカラムを休止するまで", "Pause columns not in view after"))
                Choices(listOf(60 to tr("1 分", "1 min"), 300 to tr("5 分", "5 min"), 900 to tr("15 分", "15 min")), s.suspendAfterSecs) { update(s.copy(suspendAfterSecs = it, discardAfterSecs = maxOf(it, s.discardAfterSecs))) }
                Text(tr("休止したカラムを閉じるまで", "Unload paused columns after"))
                Choices(listOf(900 to tr("15 分", "15 min"), 1800 to tr("30 分", "30 min"), 7200 to tr("2 時間", "2 hours")), s.discardAfterSecs) { update(s.copy(discardAfterSecs = it, suspendAfterSecs = minOf(it, s.suspendAfterSecs))) }
            }
            Section(Glyph.Image, tr("外観", "Appearance")) {
                Choices(listOf(Theme.Light to tr("ライト", "Light"), Theme.Dark to tr("ダーク", "Dark"), Theme.System to tr("OS に合わせる", "System")), s.theme) { update(s.copy(theme = it)) }
            }
            Section(Glyph.Globe, tr("言語", "Language")) {
                // 読めない言語になっていても選び直せるように、言語の名前は訳さない
                Choices(listOf(Language.System to tr("OS に合わせる", "System"), Language.Ja to "日本語", Language.En to "English"), s.language) { update(s.copy(language = it)) }
            }
            Section(Glyph.Computer, tr("PC との同期", "Sync with your PC")) { SyncItems(app) }
            Section(Glyph.Link, tr("ほかのアプリのリンク", "Links from other apps")) {
                Text(tr("スマホの設定でサイトを選ぶと、そのサイトの投稿などのリンクを snacchi で開けます。", "Pick sites in your phone’s settings to open their links, such as posts, in snacchi."), color = p.textMuted, fontSize = 13.sp)
                Text(tr("X などの公式アプリをインストールしている場合は、先にスマホの設定で、公式アプリの「デフォルトで開く」をリンクを開かない設定に変更してください。変更しないと、リンクは公式アプリで開きます。サイトを選ぶ一覧に、そのサイトが表示されないこともあります。", "If you have a site’s official app, such as X, first go to your phone’s settings and turn off links on that app’s “Open by default” screen. Otherwise, links keep opening in that app, and the site may not appear in the list for snacchi."), color = p.textMuted, fontSize = 13.sp)
                SoftButton({ app.pickLinks() }) { Text(tr("スマホの設定を開く", "Open phone settings")) }
            }
            Section(Glyph.Copy, tr("カラムと設定のファイル", "Columns and settings file")) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SoftButton({ app.pickExport() }) { Text(tr("書き出す", "Export")) }
                    SoftButton({ app.pickImport() }) { Text(tr("読み込む", "Import")) }
                }
            }
            Text("snacchi ${BuildConfig.VERSION_NAME}", color = p.textMuted, fontSize = 12.sp)
        }
    }
    editing?.let { ProfileDialog(app, it) { editing = null } }
}

@Composable
private fun ColumnScope.SyncItems(app: AppState) {
    val p = LocalPalette.current
    val sync = app.syncer
    val pairing = sync.pairing
    if (pairing == null) {
        Text(tr("「あとで見る」とプロファイルを、同じ Wi-Fi にいる PC と同期できます。PC の設定で同期をオンにして「スマホをつなぐ」を押し、表示された QR コードを読み取ってください。", "Syncs your saved posts and profiles with a PC on the same Wi-Fi. In the PC settings, turn on syncing, select “Connect a phone”, then scan the QR code."), color = p.textMuted, fontSize = 13.sp)
        SoftButton({ app.scanSyncCode() }, enabled = !sync.running) { Text(if (sync.running) tr("つないでいます…", "Connecting…") else tr("QR コードを読み取る", "Scan QR code")) }
        return
    }
    var stopping by remember { mutableStateOf(false) }
    Text(pairing.pc, fontWeight = FontWeight.Bold)
    pairing.syncedAt?.let { Text(tr("最後の同期：", "Last synced: ") + dateTime(it), color = p.textMuted, fontSize = 13.sp) }
    sync.problem?.let { Text(it, color = p.danger, fontSize = 13.sp) }
    sync.versionGap?.let { Warning(it) }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SyncButton(app)
        SoftButton({ stopping = true }, danger = true) { Text(tr("同期をやめる", "Stop syncing")) }
    }
    val on = app.syncChoices
    SyncSwitchRow(tr("あとで見る", "Saved posts"), on.later.on) { app.dispatch(Command.SetSyncFeature(SyncFeature.Later, it)) }
    SyncSwitchRow(tr("プロファイル", "Profiles"), on.profiles.on) { app.dispatch(Command.SetSyncFeature(SyncFeature.Profiles, it)) }
    if (on.profiles.on) {
        Text(tr("オンにしたプロファイルは PC とスマホの両方に追加され、名前、アイコン、削除も同期されます。ログインは、それぞれで必要です。", "Profiles you turn on are added on both your PC and phone, and their names, icons, and deletion are synced. You log in on each device."), color = p.textMuted, fontSize = 13.sp)
        val rows = app.syncRows
        fun set(list: List<SyncRow>, on: Boolean) = app.dispatch(Command.SetProfileSync(list.map { ProfileName(it.profile.site, it.profile.name) }, on))
        if (rows.size > 1) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SoftButton({ set(rows, true) }, enabled = rows.any { !it.on }) { Text(tr("全部オン", "Turn all on")) }
            SoftButton({ set(rows, false) }, enabled = rows.any { it.on }) { Text(tr("全部オフ", "Turn all off")) }
        }
        rows.forEach { r ->
            Row(Modifier.fillMaxWidth().toggleable(r.on, role = Role.Switch) { set(listOf(r), it) }.padding(start = 8.dp).heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                SiteMark(r.profile, 28.dp)
                Column(Modifier.weight(1f)) {
                    Text(r.profile.name)
                    if (r.onlyOnPc) Text(tr("PC にあります", "On your PC"), color = p.textMuted, fontSize = 12.sp)
                }
                Switch(r.on, null)
            }
        }
    }
    if (stopping) AlertDialog(
        { stopping = false }, title = { Text(tr("同期をやめますか？", "Stop syncing?")) },
        text = { Text(tr("スマホと PC の「あとで見る」とプロファイルは、どちらもそのまま残ります。また同期するには、QR コードを読み取り直します。", "The saved posts and profiles on your phone and PC both stay as they are. To sync again, scan the QR code again.")) },
        confirmButton = { DangerButton({ stopping = false; sync.disconnect() }) { Text(tr("同期をやめる", "Stop syncing")) } },
        dismissButton = { PlainButton({ stopping = false }) { Text(tr("キャンセル", "Cancel")) } },
    )
}

@Composable
private fun SyncSwitchRow(label: String, on: Boolean, onChange: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().toggleable(on, role = Role.Switch, onValueChange = onChange).heightIn(min = 48.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text(label)
        Switch(on, null)
    }

private fun dateTime(secs: Long): String {
    val locale = if (Langs.now == Lang.Ja) Locale.JAPANESE else Locale.ENGLISH
    return DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT).withLocale(locale).withZone(ZoneId.systemDefault()).format(Instant.ofEpochSecond(secs))
}

/** PC とつないでいるときに出す */
@Composable
fun SyncButton(app: AppState) {
    val running = app.syncer.running
    SoftButton({ app.syncNow() }, enabled = !running) { Text(if (running) tr("同期中…", "Syncing…") else tr("今すぐ同期", "Sync now")) }
}

/** 選んだフォルダの、人が読める名前 */
private fun folderName(saveRoot: String): String {
    if (saveRoot.isEmpty()) return "Pictures/snacchi"
    val id = DocumentsContract.getTreeDocumentId(saveRoot.toUri())
    val path = id.substringAfter(':')
    // primary は本体。それ以外は SD カードなど
    return if (id.startsWith("primary:")) path.ifEmpty { tr("本体", "Internal storage") } else tr("SD カード/$path", "SD card/$path").trimEnd('/')
}

@Composable
private fun Section(glyph: Glyph, title: String, content: @Composable ColumnScope.() -> Unit) {
    val p = LocalPalette.current
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(p.surface).padding(16.dp), Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphIcon(glyph, null, Modifier.size(20.dp), p.accent)
            Text(title, fontWeight = FontWeight.Bold, fontSize = 15.sp)
        }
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
        Text(tr("通知を止める時間帯", "Quiet hours"))
        Switch(hours.on, { onChange(hours.copy(on = it)) })
    }
    if (!hours.on) return
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        TimeButton(tr("開始", "Start"), hours.startMins) { onChange(hours.copy(startMins = it)) }
        Text(tr("〜", "–"))
        TimeButton(tr("終了", "End"), hours.endMins) { onChange(hours.copy(endMins = it)) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TimeButton(label: String, mins: Int, onPick: (Int) -> Unit) {
    var picking by remember { mutableStateOf(false) }
    val time = "%d:%02d".format(mins / 60, mins % 60)
    SoftButton({ picking = true }, Modifier.semantics { contentDescription = "$label $time" }) { Text(time) }
    if (!picking) return
    val state = rememberTimePickerState(mins / 60, mins % 60, is24Hour = true)
    AlertDialog(
        { picking = false }, title = { Text(label) },
        text = { Box(Modifier.fillMaxWidth(), Alignment.Center) { TimeInput(state) } },
        confirmButton = { Button({ picking = false; onPick(state.hour * 60 + state.minute) }) { Text("OK") } },
        dismissButton = { PlainButton({ picking = false }) { Text(tr("キャンセル", "Cancel")) } },
    )
}

@Composable
private fun ProfileDialog(app: AppState, profile: Profile, onClose: () -> Unit) {
    var name by remember { mutableStateOf(profile.name) }
    var deleting by remember { mutableStateOf(false) }
    val used = app.workspace.columns.count { it.profile == profile.id }
    if (deleting) {
        AlertDialog(
            onClose, title = { Text(tr("「${profile.name}」を削除しますか？", "Delete “${profile.name}”?")) },
            text = { Text(tr("このアカウントのログイン情報が消えます。", "This logs out the account on this device.") + (if (used > 0) tr("使っているカラム $used 個も閉じます。", " This also closes ${plural(used, "column")}.") else "") + if (app.deletesOnPc(profile)) tr("同期しているので PC からも削除され、PC でのログイン情報も消えます。", " It’s synced, so it’s also deleted from your PC and logged out there.") else "") },
            confirmButton = { DangerButton({ app.dispatch(Command.DeleteProfile(profile.id)); onClose() }) { Text(tr("削除", "Delete")) } },
            dismissButton = { PlainButton(onClose) { Text(tr("キャンセル", "Cancel")) } },
        )
    } else {
        AlertDialog(
            onClose, title = { Text(tr("プロファイル", "Profile")) },
            text = { OutlinedTextField(name, { name = it }, label = { Text(tr("名前", "Name")) }, singleLine = true) },
            confirmButton = { Button({ if (app.dispatch(Command.RenameProfile(profile.id, name))) onClose() }, enabled = name.isNotBlank()) { Text(tr("保存", "Save")) } },
            dismissButton = { SoftButton({ deleting = true }, danger = true) { Text(tr("削除", "Delete")) } },
        )
    }
}
