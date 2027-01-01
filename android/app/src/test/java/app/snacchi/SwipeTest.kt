package app.snacchi

import app.snacchi.site.DragAxis
import app.snacchi.site.SwipeTracker
import app.snacchi.site.SwipeTracker.Step
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SwipeTest {
    private fun swipe(x: Float = 200f, free: Boolean? = true) = SwipeTracker().apply { down(x, 400f, 400f); this.free = free }

    @Test fun aClearSidewaysMoveIsClaimed() {
        val s = swipe()
        assertEquals(Step.Site, s.move(180f, 402f))
        assertEquals(Step.Claim, s.move(165f, 404f))
        assertEquals(Step.Drag, s.move(100f, 420f))
        assertEquals(-65f, s.dx)
        assertEquals(0, s.up(400f, -50f)) // 短くてゆっくりなら戻す
    }

    @Test fun farOrFastMovesToTheNeighbour() {
        fun result(to: Float, velocity: Float) = swipe().run { move(if (to < 200) 160f else 240f, 400f); move(to, 400f); up(400f, velocity) }
        assertEquals(1, result(10f, 0f)) // 左へ大きく → 右の隣
        assertEquals(-1, result(390f, 0f))
        assertEquals(1, result(130f, -900f)) // はじいた
        assertEquals(0, result(130f, 900f)) // 途中で引き返した
    }

    @Test fun scrollingZoomingAndEdgesStayWithTheSite() {
        val vertical = swipe()
        vertical.move(195f, 370f)
        assertEquals(Step.Site, vertical.move(100f, 300f)) // 縦に始めたら、あとで横に振れても引き取らない
        val pinch = swipe().apply { leaveToSite() }
        assertEquals(Step.Site, pinch.move(100f, 400f))
        for (x in listOf(10f, 390f)) assertEquals(Step.Site, swipe(x).move(200f, 400f))
        assertNull(vertical.up(400f, -900f))
    }

    @Test fun theSiteKeepsItWhenItMovesSidewaysItself() {
        assertEquals(Step.Site, swipe(free = false).move(100f, 400f))
        val late = swipe(free = null)
        assertEquals(Step.Site, late.move(150f, 400f)) // 返事を待つ間はサイトに渡す
        late.free = true
        assertEquals(Step.Claim, late.move(140f, 400f))
    }

    @Test fun theFirstClearMoveDecidesTheAxis() {
        assertEquals(DragAxis.Undecided, DragAxis.of(-8f, 8f))
        assertEquals(DragAxis.Undecided, DragAxis.of(19f, 2f)) // 横はまだ短い
        assertEquals(DragAxis.Vertical, DragAxis.of(-3f, -12f))
        assertEquals(DragAxis.Vertical, DragAxis.of(-40f, -40f)) // 斜めは縦
        assertEquals(DragAxis.Vertical, DragAxis.of(15f, -40f)) // 速い指は、1 回の動きが大きい
        assertEquals(DragAxis.Sideways, DragAxis.of(-20f, 4f))
        assertEquals(DragAxis.Sideways, DragAxis.of(60f, 25f))
    }
}
