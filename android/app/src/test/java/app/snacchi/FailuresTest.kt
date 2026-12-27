package app.snacchi

import app.snacchi.media.SaveException
import app.snacchi.media.await
import app.snacchi.workspace.SaveFailures
import java.util.concurrent.CompletableFuture
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class FailuresTest {
    @Test fun repeatedFailuresAreToldOnce() {
        val f = SaveFailures()
        assertFalse(f.report(saved = true))
        assertTrue(f.report(saved = false))
        assertFalse(f.report(saved = false))
        assertTrue(f.failing)
        assertFalse(f.report(saved = true))
        assertTrue(f.report(saved = false))
    }

    @Test fun waitingTooLongIsAFailedSave() {
        assertThrows(SaveException::class.java) { await(CompletableFuture<String>(), 1) }
        val broken = CompletableFuture<String>().apply { completeExceptionally(IllegalStateException("x")) }
        assertEquals("x", assertThrows(SaveException::class.java) { await(broken, 1000) }.message)
        assertEquals("ok", await(CompletableFuture.completedFuture("ok"), 1000))
    }
}
