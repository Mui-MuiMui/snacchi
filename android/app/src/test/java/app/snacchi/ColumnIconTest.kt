package app.snacchi

import app.snacchi.media.IconPlace
import app.snacchi.media.dataImage
import app.snacchi.media.iconPlace
import app.snacchi.media.iconRedirect
import app.snacchi.media.isSvg
import app.snacchi.media.readUntil
import app.snacchi.site.Adapter
import app.snacchi.workspace.Command
import app.snacchi.workspace.FileColumn
import app.snacchi.workspace.FileProfile
import app.snacchi.workspace.SettingsFile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceException
import app.snacchi.workspace.apply
import app.snacchi.workspace.isIcon
import app.snacchi.workspace.toFile
import app.snacchi.workspace.workspaceFrom
import java.io.File
import java.io.InputStream
import java.net.URL
import kotlin.io.encoding.Base64
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ColumnIconTest {
    private val icon = "data:image/webp;base64,UklGRiIAAABXRUJQVlA4IBYAAAAwAQCdASoBAAEADsD+JaQAA3AAAAAA"

    @Test fun sharedCases() {
        val cases = Json.parseToJsonElement(File("../../adapters/fixtures/column-icons.json").readText()).jsonArray.map { it.jsonObject }
        assertTrue(cases.isNotEmpty())
        for (c in cases) assertEquals(c["name"]!!.jsonPrimitive.content, c["ok"]!!.jsonPrimitive.boolean, isIcon(c["icon"]!!.jsonPrimitive.content))
    }

    @Test fun aLargeImageIsRefused() {
        fun sized(bytes: Int) = "data:image/webp;base64," + Base64.Default.encode("RIFF0000WEBPVP8X".toByteArray().copyOf(bytes))
        assertTrue(isIcon(sized(40_000)))
        assertFalse(isIcon(sized(50_000)))
    }

    @Test fun anIconIsKeptWithTheColumnUntilItIsCleared() {
        var ws = Workspace().apply(Command.CreateProfile(SiteId.X, "本アカ")).apply(Command.AddColumn(SiteId.X, "p1"))
        assertFalse("icon" in ws.toFile()["columns"]!!.jsonArray[0].jsonObject)
        ws = ws.apply(Command.SetColumnIcon("c1", icon))
        assertEquals(icon, workspaceFrom(ws.toFile()).columns.single().icon)
        assertThrows(WorkspaceException::class.java) { ws.apply(Command.SetColumnIcon("c1", "C:\\icon.png")) }
        ws = ws.apply(Command.AddSet("交流用", copyCurrent = false)).apply(Command.CopyColumnToSet("c1", "s2"))
        ws = ws.apply(Command.SetColumnIcon("c1", null))
        assertEquals(listOf(null, icon), ws.columns.map { it.icon })
    }

    @Test fun anUnusableIconInTheSavedFileIsDropped() {
        val ws = Workspace().apply(Command.CreateProfile(SiteId.X, "a")).apply(Command.AddColumn(SiteId.X, "p1"))
        val edited = ws.copy(columns = ws.columns.map { it.copy(icon = "https://example.com/icon.webp") })
        assertNull(workspaceFrom(edited.toFile()).columns.single().icon)
    }

    /** この版の知らないサイトのカラムも、アイコンを付けたまま別の端末に移せる */
    @Test fun iconsOfUnknownSitesAreCarriedThrough() {
        val file = SettingsFile.of(Workspace()).copy(
            profiles = listOf(FileProfile("p1", "a", "newsite")),
            columns = listOf(FileColumn("p1", icon = icon, widthPx = 380, zoomPercent = 100, notify = false)),
        )
        val ws = workspaceFrom(Workspace().apply(Command.Import(file)).toFile())
        assertEquals(icon, SettingsFile.of(ws).columns.single().icon)
    }

    @Test fun onlySafeIconAddressesAreTakenFromThePage() {
        val good = listOf("https://example.com/a.png", "data:image/png;base64,AAAA", "https://example.com/b.ico?v=1|2")
        val bad = listOf(
            "http://example.com/a.png", "https://user@example.com/a.png", "javascript:alert(1)", "data:text/html,x", "/favicon.ico", "https://",
            "data:image/png;base64," + "A".repeat(200_000),
        )
        val raw = JsonArray((bad.map(::JsonPrimitive) + JsonPrimitive(1) + good.map(::JsonPrimitive))).toString()
        assertEquals(good, Adapter.parseIcons(raw))
        assertEquals(5, Adapter.parseIcons(JsonArray(List(8) { JsonPrimitive("https://example.com/$it.png") }).toString()).size)
        for (broken in listOf(null, "null", "{}", "not json", "\"https://example.com/\"")) assertEquals(emptyList<String>(), Adapter.parseIcons(broken))
    }

    @Test fun candidatesThatCannotBeReadAreSkipped() {
        assertTrue(isSvg("https://example.com/icon.SVG?v=2"))
        assertTrue(isSvg("data:image/svg+xml;base64,PHN2Zy8+"))
        assertFalse(isSvg("https://example.com/favicon.ico?from=a.svg"))
        assertArrayEquals(byteArrayOf(1, 2, 3), dataImage("data:image/png;base64,AQID"))
        assertNull(dataImage("data:image/png,abc"))
        assertNull(dataImage("data:image/png;base64,%%"))
    }

    @Test fun redirectsStayOnHttps() {
        val from = URL("https://example.com/favicon.ico")
        assertEquals("https://cdn.example.net/i.png", iconRedirect(from, "https://cdn.example.net/i.png")?.toString())
        assertEquals("https://example.com/i.png", iconRedirect(from, "/i.png")?.toString())
        for (to in listOf(null, "http://example.com/i.png", "https://user@example.com/i.png", "file:///data/x")) assertNull(iconRedirect(from, to))
    }

    @Test fun aServerThatNeverFinishesIsGivenUp() {
        val endless = object : InputStream() {
            override fun read() = 0
            override fun read(b: ByteArray, off: Int, len: Int): Int = 1.also { Thread.sleep(5) }
        }
        assertNull(readUntil(endless, System.nanoTime() + 50_000_000))
        assertArrayEquals(byteArrayOf(1, 2), readUntil(byteArrayOf(1, 2).inputStream(), System.nanoTime() + 5_000_000_000))
    }

    /** 選んだ画像は中央を切って埋め、ファビコンは切らずに全体を入れる */
    @Test fun aPickedImageFillsTheSquareAndAFaviconFitsInIt() {
        assertEquals(IconPlace(-64f, 0f, 256f, 128f), iconPlace(400, 200, crop = true))
        assertEquals(IconPlace(0f, 32f, 128f, 64f), iconPlace(400, 200, crop = false))
        assertEquals(IconPlace(32f, 0f, 64f, 128f), iconPlace(16, 32, crop = false))
    }
}
