package app.snacchi

import android.webkit.WebView
import org.json.JSONObject
import org.json.JSONTokener

/** アダプタの呼び出し（docs/architecture.md §3）。アダプタがなくても必ず JSON が返る */
object Adapter {
    data class Resolved(val url: String, val account: String, val media: Int, val hit: Int?)

    fun resolveAt(web: WebView, cssX: Float, cssY: Float, done: (Resolved?) -> Unit) {
        val js = "(() => { const a = window.__snacchi;" +
            " if (!a || a.protocol !== 1) return JSON.stringify({ ok: false, reason: 'adapter_missing' });" +
            " return JSON.stringify(a.resolveAt($cssX, $cssY)); })()"
        web.evaluateJavascript(js) { raw -> done(parse(raw)) }
    }

    fun newItems(web: WebView, done: (Int?) -> Unit) {
        val js = "(() => { const a = window.__snacchi; if (!a || a.protocol !== 1) return null;" +
            " try { return a.newItems(); } catch (e) { return null; } })()"
        web.evaluateJavascript(js) { raw -> done(raw?.toIntOrNull()) }
    }

    /** `raw` は、文字列を JSON の文字列リテラルにしたもの */
    private fun parse(raw: String?): Resolved? = runCatching {
        val o = JSONObject(JSONTokener(raw).nextValue() as String)
        if (!o.getBoolean("ok")) return null
        val post = o.getJSONObject("post")
        Resolved(
            url = post.getString("url"),
            account = post.getString("account"),
            media = post.getJSONArray("media").length(),
            hit = if (o.isNull("hit")) null else o.getInt("hit"),
        )
    }.getOrNull()
}
