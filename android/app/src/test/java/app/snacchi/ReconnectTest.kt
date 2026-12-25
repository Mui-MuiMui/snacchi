package app.snacchi

import android.webkit.WebViewClient
import app.snacchi.site.Reconnect
import org.junit.Assert.*
import org.junit.Test

class ReconnectTest {
    private fun exhaust(r: Reconnect, now: Long) = Reconnect.WAITS_MS.forEach { assertEquals(it, r.failed(now)) }

    @Test fun triesAFewTimesThenTellsTheUser() {
        val r = Reconnect()
        exhaust(r, 0)
        assertFalse(r.gaveUp)
        assertNull(r.failed(0))
        assertTrue(r.gaveUp)
    }

    @Test fun startsOverAfterALoadSucceeds() {
        val r = Reconnect()
        exhaust(r, 0)
        r.reset()
        exhaust(r, 0)
    }

    @Test fun triesAgainInTheBackgroundOnlyAfterGivingUpAndResting() {
        val r = Reconnect()
        exhaust(r, 0)
        assertFalse(r.due(Reconnect.REST_MS * 2))
        r.failed(1_000)
        assertFalse(r.due(Reconnect.REST_MS))
        assertTrue(r.due(1_000 + Reconnect.REST_MS))
        r.reset()
        assertFalse(r.due(Reconnect.REST_MS * 2))
    }

    @Test fun onlyConnectionFailuresAreRetried() {
        assertTrue(Reconnect.canRecover(WebViewClient.ERROR_CONNECT))
        assertTrue(Reconnect.canRecover(WebViewClient.ERROR_HOST_LOOKUP))
        assertFalse(Reconnect.canRecover(WebViewClient.ERROR_FAILED_SSL_HANDSHAKE))
        assertFalse(Reconnect.canRecover(WebViewClient.ERROR_BAD_URL))
    }
}
