package app.snacchi.site

import kotlin.math.abs

/**
 * 指で始めた縦スクロールが続いているか。指を離したあとの慣性も含む。
 * 自動更新などでページが動いた分は数えない。画面には触らない純粋な処理。長さは dp、時刻はミリ秒
 */
class VerticalMotion {
    /** 指がページに届いているか */
    var touching = false
        private set
    private var held = false
    private var releasedAt = 0L

    /** 慣性で最後に `STEP` 動いた時刻。慣性でなければ null */
    private var movedAt: Long? = null
    private var moved = 0f

    /** ページに指が触れた。慣性はここで止まる */
    fun touched() {
        touching = true
        held = false
        movedAt = null
    }

    /**
     * 指の動きが縦に決まった。ページに触れていない指なら、何もせず false を返す。動いているカラムの列に触れて止めた指などは、
     * ページに届かず、離れたことも分からない
     */
    fun dragged(): Boolean {
        held = touching
        return held
    }

    /** 指が離れたか、操作が取り消された */
    fun released(now: Long) {
        if (held) {
            movedAt = now
            releasedAt = now
        }
        touching = false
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

    /** 画面のどこにも指がない。離れた知らせを受け取れなかったときも、ここで必ず終わる */
    fun noFingers() {
        touching = false
        held = false
    }

    fun isMoving(now: Long): Boolean = held || movedAt?.let { now - it < WAIT && now - releasedAt < LONGEST } == true

    companion object {
        // この時間にこの長さも動かなければ、止まったとみなす（およそ毎秒 40dp より遅い）。
        // `STEP` を大きくすると、慣性の終わりで早く「止まった」になる
        const val STEP = 6f
        const val WAIT = 150L

        /** 慣性とみなす長さの上限。ページが自分で動き続けても、ここで終わる */
        const val LONGEST = 4000L
    }
}
