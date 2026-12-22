package app.snacchi

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.view.MotionEvent
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

/** サイトを開く WebView。プロファイルごとに Cookie を分け、Windows 版と同じアダプタを注入する */
@SuppressLint("ViewConstructor", "SetJavaScriptEnabled")
class SiteView(context: Context, val column: Column, onLongPress: (Adapter.Resolved) -> Unit) : WebView(context) {
    private var touchX = 0f
    private var touchY = 0f

    init {
        // プロファイルは、読み込みや設定より先に決める決まり
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
            ProfileStore.getInstance().getOrCreateProfile(column.profile)
            WebViewCompat.setProfile(this, column.profile)
        }
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            val adapter = context.assets.open("${column.site.id}.js").bufferedReader().use { it.readText() }
            WebViewCompat.addDocumentStartJavaScript(this, adapter, setOf("https://${column.site.host}"))
        }
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val host = request.url.host ?: return true
                val inSite = host == column.site.host || host.endsWith(".${column.site.host}") ||
                    (column.site == Site.Pommu && host.endsWith(".dlsite.com"))
                if (inSite || !request.hasGesture()) return false
                openOutside(request.url)
                return true
            }
        }
        setOnLongClickListener {
            // 入力欄では、文字の選択と貼り付けのメニューを残す
            if (hitTestResult.type == HitTestResult.EDIT_TEXT_TYPE) return@setOnLongClickListener false
            @Suppress("DEPRECATION")
            val scale = scale
            Adapter.resolveAt(this, touchX / scale, touchY / scale) { it?.let(onLongPress) }
            true
        }
        loadUrl(column.site.home)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        touchX = event.x
        touchY = event.y
        return super.onTouchEvent(event)
    }

    private fun openOutside(url: Uri) {
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW, url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            // 開けるアプリがない
        }
    }
}
