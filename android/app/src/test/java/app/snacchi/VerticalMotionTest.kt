package app.snacchi

import app.snacchi.site.VerticalMotion
import org.junit.Assert.assertEquals
import org.junit.Test

class VerticalMotionTest {
    /** 縦に動かして、時刻 1000 に指を離したところ */
    private fun flicked() = VerticalMotion().apply { touched(); dragged(); released(1000) }

    /** 16 ミリ秒ごとに `dy` ずつ動かし、最後の時刻を返す */
    private fun VerticalMotion.coast(dy: Float, from: Long, frames: Int): Long {
        repeat(frames) { scrolled(dy, from + 16L * (it + 1)) }
        return from + 16L * frames
    }

    @Test fun aHeldVerticalDragCountsEvenWhileTheFingerRests() {
        val m = VerticalMotion().apply { touched(); dragged() }
        assertEquals(true, m.isMoving(60_000))
    }

    @Test fun itLastsWhileThePageCoastsAndEndsWhenItStops() {
        val m = flicked()
        val end = m.coast(20f, 1000, 100)
        assertEquals(true, m.isMoving(end))
        assertEquals(false, m.isMoving(end + 200))
    }

    @Test fun theBarelyVisibleTailCountsAsStopped() {
        val m = flicked()
        val fast = m.coast(20f, 1000, 10)
        assertEquals(false, m.isMoving(m.coast(0.3f, fast, 30)))
    }

    @Test fun touchingThePageStopsIt() {
        val m = flicked()
        val end = m.coast(20f, 1000, 10)
        m.touched()
        assertEquals(false, m.isMoving(end))
    }

    @Test fun movesNotStartedByAFingerDoNotCount() {
        val fresh = VerticalMotion()
        assertEquals(false, fresh.isMoving(fresh.coast(20f, 1000, 10)))
        val stopped = flicked() // 慣性が終わったあとに、自動更新で動いた
        assertEquals(false, stopped.isMoving(stopped.coast(20f, 5000, 10)))
        val tap = VerticalMotion().apply { touched(); released(1000) }
        assertEquals(false, tap.isMoving(tap.coast(20f, 1000, 10)))
    }

    /** 動いているカラムの列に触れて止めた指は、ページに届かない。以前は、縦に動かし続けている扱いのままになった */
    @Test fun aFingerThatNeverReachedThePageDoesNotCount() {
        val m = VerticalMotion()
        assertEquals(false, m.dragged())
        assertEquals(false, m.isMoving(0))
        val cancelled = VerticalMotion().apply { touched(); released(1000) }
        assertEquals(false, cancelled.dragged())
    }

    @Test fun itAlwaysEnds() {
        val lost = VerticalMotion().apply { touched(); dragged(); noFingers() } // 離れた知らせが届かなかった
        assertEquals(false, lost.isMoving(0))
        val endless = flicked() // ページが自分で動き続けた
        assertEquals(false, endless.isMoving(endless.coast(20f, 1000, 300)))
    }

    @Test fun theNextTouchElsewhereDoesNotEndACoast() {
        val m = flicked()
        val end = m.coast(20f, 1000, 10)
        m.noFingers()
        assertEquals(true, m.isMoving(end))
    }
}
