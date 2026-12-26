package app.snacchi

import app.snacchi.media.FilenameVars
import app.snacchi.media.TemplateException
import app.snacchi.media.renderFilename
import app.snacchi.site.Adapter
import app.snacchi.site.BridgeException
import app.snacchi.site.PostLink
import app.snacchi.site.Resolved
import app.snacchi.site.WebAddress
import app.snacchi.update.Release
import app.snacchi.update.Version
import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceJson
import app.snacchi.workspace.checked
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.assertEquals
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

    @Test fun postLinks() {
        for (c in read("post-links.json").jsonArray.map { it.jsonObject }) {
            val url = c["url"]?.jsonPrimitive?.contentOrNull
            val expected = url?.let { PostLink(site(c["site"]!!.text), it) }
            assertEquals(c["name"]!!.text, expected, PostLink.find(c["text"]!!.text))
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

    @Test fun commandsRoundTrip() {
        for (sample in read("ipc/workspace-commands.json").jsonArray) {
            val cmd = WorkspaceJson.decodeFromJsonElement(Command.serializer(), sample)
            assertEquals(sample, WorkspaceJson.encodeToJsonElement(Command.serializer(), cmd))
        }
    }
}
