package app.snacchi

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

private val COLUMNS = listOf(
    Column("c1", Site.Chiact, "p1", "Chiact 1"),
    Column("c2", Site.Chiact, "p2", "Chiact 2"),
    Column("c3", Site.Pommu, "p3", "Pommu"),
    Column("c4", Site.X, "p4", "X"),
)
private val INDIGO = Color(0xFF2F4377)

class MainActivity : ComponentActivity() {
    private val views = mutableMapOf<String, SiteView>()
    private val clock = Handler(Looper.getMainLooper())
    private var shown = false

    /** 裏に回したときに、ページの中の時計と新着の確認がどこまで動くかを記録する（要件 §6 の 7） */
    private val probe = object : Runnable {
        override fun run() {
            val up = SystemClock.elapsedRealtime() / 1000
            views.values.forEach { v ->
                v.evaluateJavascript("(window.__ticks ??= (setInterval(() => window.__ticks++, 1000), 0)) + ' ' + document.visibilityState") { js ->
                    Adapter.newItems(v) { Log.i("snacchi-probe", "up=$up shown=$shown ${v.column.id} ticks=$js new=$it") }
                }
            }
            clock.postDelayed(this, 10_000)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        startWatch(intent)
        setContent {
            MaterialTheme(colorScheme = lightColorScheme(primary = INDIGO)) {
                App(COLUMNS, ::viewOf, ::copy)
            }
        }
        if (BuildConfig.DEBUG) clock.postDelayed(probe, 10_000)
    }

    // 前の画面を復元して開いたときは、新しい指示は onCreate ではなくこちらに届く
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        startWatch(intent)
    }

    private fun startWatch(intent: Intent) {
        if (intent.getBooleanExtra("watch", false)) startForegroundService(Intent(this, WatchService::class.java))
    }

    override fun onStart() { super.onStart(); shown = true }
    override fun onStop() { shown = false; super.onStop() }

    override fun onDestroy() {
        clock.removeCallbacks(probe)
        views.values.forEach { it.destroy() }
        super.onDestroy()
    }

    private fun viewOf(column: Column, onLongPress: (Adapter.Resolved) -> Unit): SiteView =
        views.getOrPut(column.id) { SiteView(this, column, onLongPress) }

    private fun copy(url: String) =
        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("URL", url))
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun App(columns: List<Column>, viewOf: (Column, (Adapter.Resolved) -> Unit) -> SiteView, copy: (String) -> Unit) {
    var current by remember { mutableIntStateOf(0) }
    var sheet by remember { mutableStateOf<Adapter.Resolved?>(null) }

    Surface(Modifier.fillMaxSize(), color = Color(0xFFEEEEEB)) {
        BoxWithConstraints(Modifier.safeDrawingPadding()) {
            if (maxWidth >= 600.dp) {
                Row(Modifier.fillMaxSize().horizontalScroll(rememberScrollState()).padding(8.dp), Arrangement.spacedBy(8.dp)) {
                    columns.forEach { c ->
                        Column(Modifier.width(380.dp).fillMaxHeight().background(Color.White)) {
                            Row(Modifier.height(44.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                                SiteMark(c, false)
                                Text(c.name, fontWeight = FontWeight.Bold)
                            }
                            key(c.id) {
                                AndroidView({ viewOf(c) { sheet = it } }, Modifier.fillMaxSize()) { it.visibility = View.VISIBLE }
                            }
                        }
                    }
                }
            } else {
                Column(Modifier.fillMaxSize()) {
                    Row(Modifier.fillMaxWidth().height(56.dp).background(Color.White).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                        columns.forEachIndexed { i, c -> SiteMark(c, i == current) { current = i } }
                        Text(columns[current].name, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Box(Modifier.fillMaxSize()) {
                        columns.forEachIndexed { i, c ->
                            key(c.id) {
                                AndroidView({ viewOf(c) { sheet = it } }, Modifier.fillMaxSize()) {
                                    it.visibility = if (i == current) View.VISIBLE else View.INVISIBLE
                                }
                            }
                        }
                    }
                    BackHandler {
                        val v = viewOf(columns[current]) {}
                        if (v.canGoBack()) v.goBack()
                    }
                }
            }
        }
    }

    sheet?.let { post ->
        ModalBottomSheet(onDismissRequest = { sheet = null }) {
            Column(Modifier.padding(horizontal = 24.dp).padding(bottom = 32.dp), Arrangement.spacedBy(12.dp)) {
                Text("@${post.account}", fontWeight = FontWeight.Bold)
                Text(post.url, style = MaterialTheme.typography.bodySmall)
                Text("メディア ${post.media} 件・押した画像 ${post.hit?.let { it + 1 } ?: "なし"}", style = MaterialTheme.typography.bodySmall)
                Button({ copy(post.url); sheet = null }, Modifier.fillMaxWidth()) { Text("URL をコピー") }
            }
        }
    }
}

@Composable
private fun SiteMark(column: Column, selected: Boolean, onClick: (() -> Unit)? = null) {
    Box(
        Modifier
            .size(if (selected) 44.dp else 36.dp)
            .clip(CircleShape)
            .background(Color(column.site.color))
            .semantics { contentDescription = column.name }
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier),
        Alignment.Center,
    ) { Text(column.site.mono, color = Color.White, fontWeight = FontWeight.Bold) }
}
