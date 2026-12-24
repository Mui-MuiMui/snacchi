package app.snacchi.site

import android.annotation.SuppressLint
import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.PixelCopy
import android.view.View
import android.webkit.WebView
import android.widget.FrameLayout
import android.widget.ImageView
import kotlinx.serialization.Serializable

/** アダプタの `drawn()` の値。`page` はページの見分け、`amount` は画面に出ている文や画像の量 */
@Serializable
data class Drawn(val page: Double, val amount: Int) {
    /** 新しいページに、前の 7 割の中身が出たか。残りの画像を待つより、早く動かせるほうがよい */
    fun readyAfter(before: Drawn) = page != before.page && amount * 10 >= before.amount * 7
}

/**
 * 再読み込みの間、前の画面の写しを WebView の上に重ねておく覆い。サイトは読み込み直すと、文や画像を描くまで
 * 真っ白か、仮の灰色の箱だけになる（Windows 版の `site_host/cover.rs` と同じ決まり）
 */
class ReloadCover(private val screen: () -> Activity?) {
    private val main = Handler(Looper.getMainLooper())
    private var cover: ImageView? = null
    private var asked = false

    /** 写しを重ねてから再読み込みする。重ねられないとき（見えていない、中身がないなど）は、そのまま再読み込みする */
    fun reload(w: WebView) {
        val window = screen()?.window
        val area = areaOf(w)
        if (cover != null || asked || window == null || area == null) return w.reload()
        asked = true
        var done = false
        fun finish(before: Drawn?, picture: Bitmap?) {
            if (done) return
            done = true
            asked = false
            if (before != null && picture != null && w.isShown && w.width == picture.width) put(w, before, picture)
            w.reload()
        }
        // 固まったページは、聞いても答えない
        main.postDelayed({ finish(null, null) }, CAPTURE_LIMIT_MS)
        w.evaluateJavascript(Adapter.DRAWN) { raw ->
            val before = Adapter.parseDrawn(raw)?.takeIf { it.amount > 0 }
            if (before == null || done) return@evaluateJavascript finish(null, null)
            val picture = Bitmap.createBitmap(area.width(), area.height(), Bitmap.Config.ARGB_8888)
            try {
                PixelCopy.request(window, area, picture, { finish(before, picture.takeIf { _ -> it == PixelCopy.SUCCESS }) }, main)
            } catch (_: IllegalArgumentException) { // 画面がちょうど消えたとき
                finish(null, null)
            }
        }
    }

    fun lift() {
        val c = cover ?: return
        cover = null
        (c.parent as? FrameLayout)?.removeView(c)
    }

    /** ウィンドウの中での場所。全部が見えていなければ null */
    private fun areaOf(w: WebView): Rect? {
        if (!w.isShown || w.windowVisibility != View.VISIBLE || w.width == 0 || w.height == 0 || w.parent !is FrameLayout) return null
        val (x, y) = IntArray(2).also(w::getLocationInWindow)
        val area = Rect(x, y, x + w.width, y + w.height)
        return area.takeIf { Rect(0, 0, w.rootView.width, w.rootView.height).contains(it) }
    }

    @SuppressLint("ClickableViewAccessibility") // 触れた指は、そのまま下のサイトに渡す
    private fun put(w: WebView, before: Drawn, picture: Bitmap) {
        val c = ImageView(w.context)
        c.setImageBitmap(picture)
        c.scaleType = ImageView.ScaleType.FIT_XY
        c.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        c.setOnTouchListener { _, _ ->
            c.post { if (cover === c) lift() }
            false
        }
        (w.parent as FrameLayout).addView(c, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        cover = c
        val until = SystemClock.elapsedRealtime() + LIMIT_MS
        var ready = false
        val poll = object : Runnable {
            override fun run() {
                if (cover !== c) return
                // 中身が出たのを見たら、描かれるのを待って、次に確かめるときに外す
                if (ready || !w.isShown || w.width != picture.width || SystemClock.elapsedRealtime() >= until) return lift()
                w.evaluateJavascript(Adapter.DRAWN) { ready = Adapter.parseDrawn(it)?.readyAfter(before) == true }
                main.postDelayed(this, POLL_MS)
            }
        }
        main.postDelayed(poll, POLL_MS)
    }

    private companion object {
        const val POLL_MS = 100L
        const val LIMIT_MS = 4000L
        const val CAPTURE_LIMIT_MS = 700L
    }
}
