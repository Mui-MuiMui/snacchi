package app.snacchi.site

import android.webkit.WebView
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import kotlin.math.roundToInt

/**
 * ページ全体の拡大率。Android の WebView にはこの設定がないので、ページの viewport の指定を差し替えて、
 * 計算上の幅を「画面の幅 ÷ 拡大率」にする。文字だけでなく全体が変わり、横にはみ出さない。
 * `phoneWidth` があれば、広いカラムでも、等倍のときの幅をそこまでにする（`SiteId.phoneWidth`）
 */
class PageZoom(private val web: WebView, private val phoneWidth: Int?) {
    private var script: ScriptHandler? = null
    private var percent = 100
    private var width = 0f

    fun set(percent: Int) = apply(percent, width)

    /** カラムの幅（dp）が決まったときと、変わったとき（Fold の開閉、回転） */
    fun resized(width: Float) = apply(percent, width)

    private fun apply(percent: Int, width: Float) {
        val before = pageWidth(this.width, this.percent, phoneWidth)
        val css = pageWidth(width, percent, phoneWidth)
        val same = css == before && (css == null || width == this.width)
        this.percent = percent
        this.width = width
        if (same || width <= 0f) return
        script?.remove()
        script = null
        web.settings.useWideViewPort = css != null
        if (css != null) script = WebViewCompat.addDocumentStartJavaScript(web, js(css), setOf("*"))
        web.evaluateJavascript(js(css), null)
    }

    /** サイトがあとから自分の指定を足しても効くように、こちらの指定を最後に置き直す */
    private fun js(css: Int?): String {
        val content = if (css == null) {
            "width=device-width, initial-scale=1"
        } else {
            // 幅も伝えないと、パソコン用の 980 とみなされる
            val z = width / css
            "width=$css, initial-scale=$z, minimum-scale=$z, maximum-scale=$z"
        }
        return """
        (() => {
          if (window.top !== window) return;
          const own = 'data-snacchi-zoom';
          const content = '$content';
          const put = () => {
            if (!document.head) return;
            const all = document.querySelectorAll('meta[name=viewport]');
            const last = all[all.length - 1];
            if (last && last.hasAttribute(own) && last.content === content) return;
            document.querySelectorAll('meta[' + own + ']').forEach((m) => m.remove());
            const m = document.createElement('meta');
            m.name = 'viewport'; m.setAttribute(own, ''); m.content = content;
            document.head.append(m);
          };
          window.__snacchi_zoom?.disconnect();
          const o = window.__snacchi_zoom = new MutationObserver(put);
          o.observe(document, { childList: true, subtree: true });
          put();
        })()
        """.trimIndent()
    }
}

/** ページに伝える幅（CSS の px）。カラムの幅のままでよければ null で、サイトに何もしない */
fun pageWidth(width: Float, percent: Int, phoneWidth: Int?): Int? {
    val base = if (phoneWidth != null) minOf(width, phoneWidth.toFloat()) else width
    return if (percent == 100 && base == width) null else (base * 100 / percent).roundToInt()
}
