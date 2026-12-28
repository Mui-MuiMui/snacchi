package app.snacchi

import app.snacchi.media.FilenameVars
import app.snacchi.media.Hls
import app.snacchi.media.TemplateException
import app.snacchi.media.renderFilename
import app.snacchi.media.settleTemplate
import app.snacchi.media.validateTemplate
import app.snacchi.site.Adapter
import app.snacchi.site.BridgeException
import app.snacchi.site.PostLink
import app.snacchi.site.Resolved
import app.snacchi.site.WebAddress
import app.snacchi.update.Release
import app.snacchi.update.Version
import app.snacchi.workspace.Command
import app.snacchi.workspace.QuietHours
import app.snacchi.workspace.Settings
import app.snacchi.workspace.SettingsFile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceException
import app.snacchi.workspace.WorkspaceJson
import app.snacchi.workspace.apply
import app.snacchi.workspace.checked
import app.snacchi.workspace.postLength
import app.snacchi.workspace.startPage
import app.snacchi.workspace.toFile
import app.snacchi.workspace.workspaceFrom
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** `adapters/fixtures/` を Kotlin の処理に通す。同じ見本を Rust のテストも読む */
class SharedFixturesTest {
    private val fixtures = File("../../adapters/fixtures")
    private fun read(path: String) = Json.parseToJsonElement(fixtures.resolve(path).readText())
    private fun site(id: String) = SiteId.entries.first { it.id == id }
    private val JsonElement.text get() = jsonPrimitive.content

    @Test fun everyResolveSamplePasses() {
        val files = fixtures.resolve("resolve").listFiles()!!.filter { it.name != "reject-cases.json" }
        assertTrue(files.size >= 8)
        for (f in files) {
            val site = SiteId.entries.firstOrNull { f.name.startsWith(it.id + "-") } ?: SiteId.X
            val ok = Json.parseToJsonElement(f.readText()).jsonObject["ok"]!!.jsonPrimitive.boolean
            assertEquals(f.name, ok, Adapter.parseResolve(site, f.readText()) is Resolved.Found)
        }
    }

    @Test fun everyRejectCaseIsRejected() {
        for (c in read("resolve/reject-cases.json").jsonArray.map { it.jsonObject }) {
            val got = runCatching { Adapter.parseResolve(site(c["site"]!!.text), c["input"].toString()) }
            assertEquals(c["name"]!!.text, c["error"]!!.text, (got.exceptionOrNull() as? BridgeException)?.code)
        }
    }

    @Test fun filenames() {
        for (c in read("filename-cases.json").jsonArray.map { it.jsonObject }) {
            val v = c["vars"]!!.jsonObject
            val vars = FilenameVars(
                site(v["site"]!!.text), v["account"]!!.text, v["postId"]!!.text, v["mediaId"]!!.jsonPrimitive.contentOrNull,
                v["n"]!!.jsonPrimitive.int, v["date"]!!.text, v["ext"]!!.text,
            )
            val got = runCatching { renderFilename(c["template"]!!.text, vars) }
            val name = c["name"]!!.text
            c["expected"]?.let { assertEquals(name, it.text, got.getOrNull()) }
            c["error"]?.let { assertEquals(name, it.text, (got.exceptionOrNull() as? TemplateException)?.code) }
        }
    }

    /** 設定で受け付ける形式と、前のバージョンで決めた形式の直し方 */
    @Test fun filenameTemplates() {
        for (c in read("filename-templates.json").jsonArray.map { it.jsonObject }) {
            val name = c["name"]!!.text
            val template = c["template"]!!.text
            val got = runCatching { validateTemplate(template) }.exceptionOrNull() as? TemplateException
            assertEquals(name, c["error"]?.text, got?.code)
            assertEquals(name, c["settled"]!!.text, settleTemplate(template))
        }
    }

    @Test fun postLinks() {
        for (c in read("post-links.json").jsonArray.map { it.jsonObject }) {
            val url = c["url"]?.jsonPrimitive?.contentOrNull
            val expected = url?.let { PostLink(site(c["site"]!!.text), it) }
            assertEquals(c["name"]!!.text, expected, PostLink.find(c["text"]!!.text))
        }
    }

    @Test fun searches() {
        for (c in read("searches.json").jsonArray.map { it.jsonObject }) {
            val s = site(c["site"]!!.text)
            val url = s.searchUrl(c["query"]!!.text)
            assertEquals(c["name"]!!.text, c["url"]!!.jsonPrimitive.contentOrNull, url)
            if (url != null) assertTrue(s.isSearchPage(url))
            assertFalse(s.isSearchPage(s.home ?: "https://example.com/"))
        }
    }

    @Test fun postLengths() {
        for (c in read("post-lengths.json").jsonArray.map { it.jsonObject }) {
            val text = c["text"]!!.text
            assertEquals(c["name"]!!.text, c["x"]!!.jsonPrimitive.int, postLength(SiteId.X, text)?.used)
            assertEquals(c["name"]!!.text, c["bluesky"]!!.jsonPrimitive.int, postLength(SiteId.Bluesky, text)?.used)
        }
    }

    @Test fun composePages() {
        assertTrue(SiteId.X.isComposePage(SiteId.X.composeUrl("a")!!))
        assertTrue(SiteId.X.isComposePage("https://x.com/intent/post?text=a"))
        assertFalse(SiteId.X.isComposePage("https://x.com/home"))
        assertFalse(SiteId.Pommu.isComposePage("https://ch.dlsite.com/pommu/intent/posts/create"))
    }

    @Test fun hlsPlaylists() {
        for (c in read("hls-cases.json").jsonArray.map { it.jsonObject }) {
            val expected = (c["segments"] as? JsonArray)?.map { it.text }
            assertEquals(c["name"]!!.text, expected, Hls.segments(c["url"]!!.text, c["playlist"]!!.text))
        }
    }

    @Test fun siteRules() {
        fun JsonObject.list(key: String) = this[key]!!.jsonArray.map { it.text }
        val sites = read("sites.json").jsonArray.map { it.jsonObject }
        assertEquals(SiteId.entries.map { it.id }, sites.map { it["site"]!!.text })
        for (c in sites) {
            val s = site(c["site"]!!.text)
            assertEquals(s.id, c["home"]!!.jsonPrimitive.contentOrNull, s.home)
            assertEquals(s.id, c["search"]!!.jsonPrimitive.contentOrNull, s.searchPrefix)
            assertEquals(s.id, c["compose"]!!.jsonPrimitive.contentOrNull, s.composePrefix)
            assertEquals(s.id, c.list("navigation_hosts"), s.navigationHosts)
            assertEquals(s.id, c.list("outside_hosts"), s.outsideHosts)
            assertEquals(s.id, c.list("login_entrances"), s.loginEntrances.map { it.host + it.pathPrefix })
            assertEquals(s.id, c.list("post_hosts"), listOf(s.postHost).filter { it.isNotEmpty() })
            assertEquals(s.id, c.list("media_hosts"), s.mediaHosts)
            assertEquals(s.id, c.list("media_redirect_hosts"), s.mediaRedirectHosts)
        }
    }

    @Test fun startPages() {
        for (c in read("start-pages.json").jsonArray.map { it.jsonObject }) {
            val got = runCatching { startPage(site(c["site"]!!.text), c["url"]!!.text) }.getOrNull()
            assertEquals(c["name"]!!.text, c["saved"]!!.jsonPrimitive.contentOrNull, got)
        }
    }

    @Test fun webAddresses() {
        for (c in read("web-addresses.json").jsonArray.map { it.jsonObject }) {
            val got = when (val a = WebAddress.parse(c["text"]!!.text)) {
                is WebAddress.Web -> null to a.url
                is WebAddress.Supported -> a.link.site.id to a.link.url
                WebAddress.Invalid -> null to null
            }
            assertEquals(c["name"]!!.text, c["site"]?.text to c["url"]!!.jsonPrimitive.contentOrNull, got)
        }
    }

    @Test fun updateReleases() {
        for (c in read("update-cases.json").jsonObject["releases"]!!.jsonArray.map { it.jsonObject }) {
            val got = Release.newer(c["input"].toString(), Version.parse(c["current"]!!.text)!!, c["file"]!!.text)
            assertEquals(c["name"]!!.text, c["version"]!!.jsonPrimitive.contentOrNull, got?.toString())
        }
    }

    @Test fun updateChecksums() {
        for (c in read("update-cases.json").jsonObject["checksums"]!!.jsonArray.map { it.jsonObject }) {
            assertEquals(c["name"]!!.text, c["hash"]!!.jsonPrimitive.contentOrNull, Release.checksum(c["text"]!!.text, c["file"]!!.text))
        }
    }

    @Test fun workspaceRoundTrips() {
        val sample = read("ipc/workspace.json")
        val ws = WorkspaceJson.decodeFromJsonElement(Workspace.serializer(), sample).checked()
        assertEquals(sample, WorkspaceJson.encodeToJsonElement(Workspace.serializer(), ws))
    }

    @Test fun exportsTheSharedSampleWithoutTheWindowsSettings() {
        val ws = WorkspaceJson.decodeFromJsonElement(Workspace.serializer(), read("ipc/workspace.json"))
        val windows = read("settings-file/windows.json").jsonObject
        val settings = JsonObject(windows["settings"]!!.jsonObject.filterKeys { !it.startsWith("windows_") })
        assertEquals(JsonObject(windows + ("settings" to settings)), Json.parseToJsonElement(SettingsFile.of(ws).toJson()))
    }

    @Test fun likedPostsAreCheckedOneByOne() {
        val ok = read("resolve/x-video.json").jsonObject["post"]!!
        val elsewhere = Json.parseToJsonElement(ok.toString().replace("video.twimg.com", "evil.example"))
        val posts = JsonArray(listOf(elsewhere, ok, JsonPrimitive(1))).toString()
        assertEquals(listOf(ok.jsonObject["postId"]!!.text), Adapter.parseLiked(SiteId.X, posts).map { it.postId })
        assertEquals(emptyList<Any>(), Adapter.parseLiked(SiteId.Pommu, posts))
        assertEquals(emptyList<Any>(), Adapter.parseLiked(SiteId.X, null))
        assertEquals(20, Adapter.parseLiked(SiteId.X, JsonArray(List(100) { ok }).toString()).size)
    }

    @Test fun settingsFileImports() {
        // Windows 版だけの項目は、Android の保存ファイルにはない
        val sample = read("ipc/workspace.json").jsonObject.let { JsonObject(it + ("settings" to JsonObject(it["settings"]!!.jsonObject - "close_to_tray"))) }
        for (c in read("settings-file/import-cases.json").jsonArray.map { it.jsonObject }) {
            val base = workspaceFrom(c["base"] ?: sample)
            val got = runCatching { base.apply(Command.Import(SettingsFile.parse(c["input"].toString()))) }
            val name = c["name"]!!.text
            if (c["ok"]!!.jsonPrimitive.boolean) {
                assertEquals(name, c["expected"], got.getOrThrow().toFile())
            } else {
                assertTrue("$name: ${got.exceptionOrNull()}", got.exceptionOrNull() is WorkspaceException)
            }
        }
    }

    @Test fun thingsFromANewerVersionAreKept() {
        for (c in read("newer-workspace.json").jsonArray.map { it.jsonObject }) {
            val ws = c["commands"]!!.jsonArray.fold(workspaceFrom(c["input"]!!)) { ws, cmd ->
                ws.apply(WorkspaceJson.decodeFromJsonElement(Command.serializer(), cmd))
            }
            val name = c["name"]!!.text
            assertEquals(name, c["visible"]!!.jsonArray.map { it.text }, ws.columns.map { it.id })
            assertEquals(name, c["saved"], ws.toFile())
        }
    }

    @Test fun setsSurviveARoundTrip() {
        val saved = read("column-sets.json").jsonObject["saved"]!!
        assertEquals(saved, workspaceFrom(saved).toFile())
    }

    /** `saved_by_0_3_0` は、0.3.0 のコードで `saved` を読み、`commands_in_0_3_0` を適用して保存したもの */
    @Test fun setsSurviveAVisitTo030() {
        val f = read("column-sets.json").jsonObject
        val ws = workspaceFrom(f["saved_by_0_3_0"]!!)
        assertEquals(f["sets_after"]!!.jsonObject.mapValues { it.value.text }, ws.columns.associate { it.id to it.set })
        assertEquals(f["saved"]!!.jsonObject["sets"], ws.toFile()["sets"])
        assertEquals("s2", ws.kept.columns.single().text("set"))
    }

    @Test fun aFileFromBeforeSetsIsWrittenBackUnchanged() {
        val saved = read("column-sets.json").jsonObject["saved"]!!.jsonObject
        val columns = JsonArray(saved["columns"]!!.jsonArray.map { JsonObject(it.jsonObject - "set") })
        val old = JsonObject(saved - "sets" - "current_set" + ("columns" to columns))
        val ws = workspaceFrom(old)
        assertEquals(ws.columns, ws.shown)
        assertEquals(old, ws.toFile())
    }

    @Test fun setsMoveToAnotherDevice() {
        val ws = workspaceFrom(read("column-sets.json").jsonObject["saved"]!!)
        val other = Workspace().apply(Command.Import(SettingsFile.parse(SettingsFile.of(ws).toJson())))
        fun layout(w: Workspace) = w.sets.map { s -> s.name to w.columns.filter { it.set == s.id }.map { it.site } }
        assertEquals(layout(ws), layout(other))
        assertEquals("s2", other.kept.columns.single().text("set"))
    }

    @Test fun columnsOfUnknownSitesAreExportedToo() {
        val ws = workspaceFrom(read("newer-workspace.json").jsonArray[0].jsonObject["input"]!!)
        val other = Workspace().apply(Command.Import(SettingsFile.parse(SettingsFile.of(ws).toJson())))
        fun summary(w: Workspace) = w.toFile()["columns"]!!.jsonArray.map { it.jsonObject["site"] to it.jsonObject["width_px"] }
        assertEquals(summary(ws), summary(other))
    }

    @Test fun textThatIsNotJsonIsRejected() {
        for (text in listOf("", "{ not", "[]", "\"a\"", "{\"format\":[]}")) {
            assertTrue(text, runCatching { SettingsFile.parse(text) }.exceptionOrNull() is WorkspaceException)
        }
    }

    @Test fun quietHours() {
        for (c in read("quiet-hours.json").jsonArray.map { it.jsonObject }) {
            val hours = QuietHours(true, c["start_mins"]!!.jsonPrimitive.int, c["end_mins"]!!.jsonPrimitive.int)
            for ((key, expected) in listOf("inside" to true, "outside" to false)) {
                for (now in c[key]!!.jsonArray.map { it.jsonPrimitive.int }) {
                    assertEquals("${c["name"]!!.text} $now", expected, hours.contains(now))
                    assertFalse(hours.copy(on = false).contains(now))
                }
            }
        }
    }

    @Test fun quietHoursAreSavedWhenUsedAndMoveToAnotherDevice() {
        val used = Workspace(settings = Settings(quietHours = QuietHours(true, 1320, 360)))
        assertFalse("quiet_hours" in Workspace().toFile()["settings"]!!.jsonObject)
        assertEquals(used.settings, workspaceFrom(used.toFile()).settings)
        val file = SettingsFile.of(used)
        assertEquals(used.settings.quietHours, Workspace().apply(Command.Import(file)).settings.quietHours)
        val old = file.copy(settings = file.settings.copy(quietHours = null))
        assertEquals(used.settings.quietHours, used.apply(Command.Import(old)).settings.quietHours)
    }

    @Test fun commandsRoundTrip() {
        for (sample in read("ipc/workspace-commands.json").jsonArray) {
            val cmd = WorkspaceJson.decodeFromJsonElement(Command.serializer(), sample)
            assertEquals(sample, WorkspaceJson.encodeToJsonElement(Command.serializer(), cmd))
        }
    }
}
