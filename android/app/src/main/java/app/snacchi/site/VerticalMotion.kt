package app.snacchi.site

import kotlin.math.abs

/**
 * 指で始めた縦スクロールが続いているか。指を離したあとの慣性も含む。
 * 自動更新などでページが動いた分は数えない。画面には触らない純粋な処理。長さは dp、時刻はミリ秒
 */
class VerticalMotion {
    private var held = false

    /** 慣性で最後に `STEP` 動いた時刻。慣性でなければ null */
    private var movedAt: Long? = null
    private var moved = 0f

    /** 指が触れた。慣性はここで止まる */
    fun touched() {
        held = false
        movedAt = null
    }

    /** 指の動きが縦に決まった */
    fun dragged() { held = true }

    /** 指が離れた */
    fun released(now: Long) {
        if (held) movedAt = now
        held = false
        moved = 0f
    }

    fun scrolled(dy: Float, now: Long) {
        if (held || !isMoving(now)) {
            movedAt = null // 止まったあとの動きは、慣性ではない
            return
        }
        moved += dy
        if (abs(moved) < STEP) return
        moved = 0f
        movedAt = now
    }

    fun isMoving(now: Long): Boolean = held || movedAt?.let { now - it < WAIT } == true

    companion object {
        // この時間にこの長さも動かなければ、止まったとみなす（およそ毎秒 40dp より遅い）。
        // `STEP` を大きくすると、慣性の終わりで早く「止まった」になる
        const val STEP = 6f
        const val WAIT = 150L
    }
}
