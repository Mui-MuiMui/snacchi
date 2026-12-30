package app.snacchi

import app.snacchi.site.pageWidth
import app.snacchi.site.phoneUserAgent
import app.snacchi.site.phoneWidth
import app.snacchi.workspace.SiteId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PhoneLayoutTest {
    private val x = SiteId.X.phoneWidth

    @Test fun aLargeScreenIdentifiesAsAPhone() {
        val start = "Mozilla/5.0 (Linux; Android 10; K; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/149.0.0.0"
        assertEquals("$start Mobile Safari/537.36", phoneUserAgent("$start Safari/537.36"))
        assertEquals("$start Mobile Safari/537.36", phoneUserAgent("$start Mobile Safari/537.36"))
    }

    @Test fun wideColumnsStayNarrowerThanTheSideMenuLayout() {
        assertNull(pageWidth(399f, 100, x)) // 開いた Fold に 2 本。サイトに何もしない
        assertEquals(499, pageWidth(600f, 100, x))
        assertEquals(599, pageWidth(600f, 100, SiteId.Chiact.phoneWidth))
        assertNull(pageWidth(600f, 100, SiteId.Bluesky.phoneWidth))
    }

    @Test fun theColumnZoomStillWorks() {
        assertEquals(416, pageWidth(600f, 120, x))
        assertEquals(554, pageWidth(600f, 90, x))
        assertEquals(500, pageWidth(400f, 80, x))
        assertEquals(500, pageWidth(400f, 80, null))
    }
}
