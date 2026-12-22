package app.snacchi

import androidx.compose.ui.unit.dp
import app.snacchi.ui.fittedWidth
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LayoutTest {
    @Test fun wholeColumnsFitTheScreen() {
        assertEquals(309.dp, fittedWidth(626.dp, 4)) // Fold の内側（およそ 690dp からサイドバーなどを引いた幅）に 2 本
        assertEquals(600.dp, fittedWidth(626.dp, 1)) // 1 本しかなければ広く使う
        for (room in 620..1400 step 7) {
            val w = fittedWidth(room.dp, 9)
            assertTrue("$room: $w", w >= 300.dp)
            val fit = Math.round((room + 8) / (w.value + 8))
            assertEquals(room.toFloat(), fit * w.value + (fit - 1) * 8, 0.1f)
        }
    }
}
