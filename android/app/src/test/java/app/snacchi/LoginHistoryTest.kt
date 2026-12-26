package app.snacchi

import app.snacchi.site.leftLogin
import app.snacchi.workspace.SiteId
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Rust と同じ見本（`adapters/fixtures/login-history.json`）で確かめる */
class LoginHistoryTest {
    private val cases = Json.decodeFromString<Map<String, Map<SiteId, List<String>>>>(File("../../adapters/fixtures/login-history.json").readText())

    @Test fun onlyTheSitePageAfterTheLoginEndsIt() {
        for ((site, flow) in cases.getValue("logins")) for (n in 0..flow.size) {
            assertEquals("$site ${flow.take(n)}", n == flow.size, leftLogin(site, flow.take(n)))
        }
    }

    @Test fun ordinaryPagesKeepTheirHistory() {
        for ((site, visited) in cases.getValue("ordinary")) for (n in 0..visited.size) {
            assertEquals("$site ${visited.take(n)}", false, leftLogin(site, visited.take(n)))
        }
    }
}
