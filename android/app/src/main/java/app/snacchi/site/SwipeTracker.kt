package app.snacchi.site

import kotlin.math.abs

/**
 * サイトの上の横スワイプを見分ける。画面には触らない純粋な処理。長さは dp。
 *
 * はっきり横に動き、その場所の横の動きをサイトが使わないと分かったときだけ、カラムの切り替えとして引き取る。
 * 引き取るまでは、すべてサイトに渡す
 */
class SwipeTracker {
    enum class Step { Site, Claim, Drag }

    private var startX = 0f
    private var startY = 0f
    private var alive = false
    private var dragging = false

    /** サイトが使わない場所か。アダプタの返事が来るまで null */
    var free: Boolean? = null

    /** 引き取ってからの横の動き */
    var dx = 0f
        private set
    private var claimedAt = 0f

    fun down(x: Float, y: Float, width: Float) {
        startX = x
        startY = y
        free = null
        dragging = false
        dx = 0f
        // 端から始めたものは、OS の「戻る」に譲る
        alive = x > EDGE && x < width - EDGE
    }

    fun move(x: Float, y: Float): Step {
        if (dragging) {
            dx = x - claimedAt
            return Step.Drag
        }
        val h = abs(x - startX)
        val v = abs(y - startY)
        if (v > SLOP && v > h / STEEP) alive = false // 縦のスクロール
        if (!alive || free != true || h < CLAIM || h < v * STEEP) return Step.Site
        dragging = true
        claimedAt = x
        return Step.Claim
    }

    /** 2 本目の指が触れた。拡大の操作なので引き取らない */
    fun secondFinger() { alive = false }

    /** 指が離れた。隣へ移るなら -1（左の隣）か 1（右の隣）、戻すなら 0。引き取っていなければ null。`velocity` は dp/秒 */
    fun up(width: Float, velocity: Float): Int? {
        if (!dragging) return null
        dragging = false
        val flung = abs(velocity) > FLING && velocity * dx > 0 && abs(dx) > SLOP
        val to = if (dx < 0) 1 else -1
        return if (flung || abs(dx) > width * 0.35f) to else 0
    }

    private companion object {
        const val EDGE = 24f
        const val SLOP = 12f
        const val CLAIM = 28f
        const val FLING = 500f

        /** 横が縦の何倍なら「はっきり横」とみなすか */
        const val STEEP = 2f
    }
}
