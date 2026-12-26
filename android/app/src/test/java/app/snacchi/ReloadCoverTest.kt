package app.snacchi

import app.snacchi.site.Adapter
import app.snacchi.site.Drawn
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReloadCoverTest {
    private val before = Drawn(1.5, 50)

    @Test fun waitsUntilMostOfTheNewPageIsDrawn() {
        assertFalse(before.readyAfter(before)) // 頼んだ直後は、まだ前のページが答える
        assertFalse(Drawn(2.5, 34).readyAfter(before))
        assertTrue(Drawn(2.5, 35).readyAfter(before))
    }

    @Test fun unreadableValuesAreNull() {
        for (raw in listOf(null, "null", "", "3", """{"page":1}""")) assertNull(Adapter.parseDrawn(raw))
        assertEquals(before, Adapter.parseDrawn("""{"page":1.5,"amount":50}"""))
    }
}
