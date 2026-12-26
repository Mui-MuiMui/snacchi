package app.snacchi.site

import android.webkit.WebView
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import kotlin.math.roundToInt

/**
 * ページ全体の拡大率。Android の WebView にはこの設定がないので、ページの viewport の指定を差し替えて、
 * 計算上の幅を「画面の幅 ÷ 拡大率」にする。文字だけでなく全体が変わり、横にはみ出さない
 */
class PageZoom(private val web: WebView) {
    private var script: ScriptHandler? = null
    private var percent = 100
    private var width = 0f

    fun set(percent: Int) = apply(percent, width)

    /** カラムの幅（dp）が決まったときと、変わったとき（Fold の開閉、回転） */
    fun resized(width: Float) = apply(percent, width)

    private fun apply(percent: Int, width: Float) {
        val same = percent == this.percent && (width == this.width || percent == 100)
        this.percent = percent
        this.width = width
        if (same || width <= 0f) return
        script?.remove()
        script = null
        // 等倍のときは、サイトに何もしない
        web.settings.useWideViewPort = percent != 100
        if (percent != 100) script = WebViewCompat.addDocumentStartJavaScript(web, js(), setOf("*"))
        web.evaluateJavascript(js(), null)
    }

    /** サイトがあとから自分の指定を足しても効くように、こちらの指定を最後に置き直す */
    private fun js(): String {
        val content = if (percent == 100) {
            "width=device-width, initial-scale=1"
        } else {
            // 幅も伝えないと、パソコン用の 980 とみなされる
            val css = (width * 100 / percent).roundToInt()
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
