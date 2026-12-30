package app.snacchi

import app.snacchi.sync.Channel
import app.snacchi.sync.Lan
import app.snacchi.sync.Pairing
import app.snacchi.sync.Reply
import app.snacchi.sync.Request
import app.snacchi.sync.SyncClient
import app.snacchi.sync.Unreadable
import app.snacchi.sync.Wire
import app.snacchi.sync.versionGap
import app.snacchi.update.Version
import app.snacchi.workspace.Gone
import app.snacchi.workspace.LaterPost
import app.snacchi.workspace.ReadLater
import app.snacchi.workspace.SharedProfile
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Command
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.apply
import app.snacchi.workspace.onlyOnPc
import app.snacchi.workspace.sharedProfiles
import app.snacchi.workspace.takeIcons
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.Base64
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class SyncTest {
    private val fixtures = File("../../adapters/fixtures/sync")
    private val url = "https://x.com/a/status/1"
    private fun post(at: Long) = LaterPost(SiteId.X, url, "a", savedAt = at)

    private fun listOf(json: JsonObject) = ReadLater.parse(json.toString())

    @Test fun theNewerOfAddAndDeleteWins() {
        for (c in Json.parseToJsonElement(fixtures.resolve("merge-cases.json").readText()).jsonArray.map { it.jsonObject }) {
            val theirs = listOf(c["theirs"]!!.jsonObject)
            val merged = listOf(c["mine"]!!.jsonObject).merge(c["theirs"]!!.jsonObject["posts"]!!.jsonArray, theirs.deleted)
            val after = merged.shared.map { p -> listOfNotNull("url", "saved_at", "text").mapNotNull { p.jsonObject[it]?.jsonPrimitive?.contentOrNull }.joinToString(" ") }
            fun strings(key: String) = (c[key] as JsonArray).map { it.jsonPrimitive.content }
            assertEquals("${c["name"]}", strings("after"), after)
            assertEquals("${c["name"]}", strings("deleted_left"), merged.deleted.map { it.url })
        }
    }

    @Test fun deletionsAreKeptOnlyUntilThePcHasThem() {
        val list = ReadLater().with(post(100))
        assertEquals(emptyList<Gone>(), list.without(url, 200, record = false).deleted)
        val removed = list.without(url, 200, record = true)
        assertEquals(removed.deleted, ReadLater.parse(removed.toJson()).deleted)
        assertEquals(emptyList<Gone>(), removed.delivered(removed.deleted).deleted)
        val days90 = 90L * 24 * 60 * 60
        assertEquals(1, removed.forgetOld(200 + days90 - 1).deleted.size)
        assertEquals(0, removed.forgetOld(200 + days90).deleted.size)
    }

    @Test fun theLastOperationWinsEvenWithinTheSameSecond() {
        val removed = ReadLater().with(post(500)).without(url, 200, record = true)
        assertEquals(500, removed.deleted.single().at)
        val again = removed.with(post(200))
        assertEquals(501, again.posts.single().savedAt)
        assertEquals(emptyList<Gone>(), again.deleted)
    }

    @Test fun profilesFollowTheSameRulesAsThePc() {
        val sample = Json.parseToJsonElement(fixtures.resolve("profile-cases.json").readText()).jsonObject
        val icons = sample["icons"]!!.jsonObject
        for (c in sample["cases"]!!.jsonArray.map { it.jsonObject }) {
            val name = c["name"].toString()
            // 見本では、アイコンを `a` や `b` と書く
            fun items(key: String) = c[key]!!.jsonArray.map { v -> if (v is JsonObject) JsonObject(v.mapValues { (k, x) -> if (k == "icon") icons[x.jsonPrimitive.content] ?: x else x }) else v }
            var ws = Workspace()
            for (p in items("profiles").map { it.jsonObject }) ws = ws.apply(Command.CreateProfile(SiteId.entries.first { it.id == p["site"]!!.jsonPrimitive.content }, p["name"]!!.jsonPrimitive.content))
            for (v in items("columns").map { it.jsonObject }) {
                val p = ws.profiles.first { it.id == v["profile"]!!.jsonPrimitive.content }
                ws = ws.apply(if (p.site == SiteId.Web) Command.AddWebColumn("https://example.com/", p.id) else Command.AddColumn(p.site, p.id))
                ws = ws.copy(columns = ws.columns.dropLast(1) + ws.columns.last().copy(icon = v["icon"]?.jsonPrimitive?.contentOrNull, iconAt = v["icon_at"]?.jsonPrimitive?.longOrNull))
            }
            assertEquals(name, items("sent"), ws.sharedProfiles.map { Json.encodeToJsonElement(it) })
            val theirs = SharedProfile.read(items("theirs"))
            assertEquals(name, items("read"), theirs.map { Json.encodeToJsonElement(it) })
            val after = ws.takeIcons(theirs)
            assertEquals(name, c["after_on_phone"]!!.jsonArray.map { i -> i.jsonPrimitive.contentOrNull?.let { icons[it]!!.jsonPrimitive.content } }, after.columns.map { it.icon })
            assertEquals(name, after, after.takeIcons(theirs))
        }
    }

    @Test fun aProfileOnlyOnThePcIsOfferedUntilItIsAdded() {
        val pc = listOf(SharedProfile(SiteId.X, "Main"), SharedProfile(SiteId.Pommu, "絵", iconAt = 5))
        val ws = Workspace().apply(Command.CreateProfile(SiteId.X, "main"))
        assertEquals(listOf(pc[1]), ws.onlyOnPc(pc))
        val added = ws.apply(Command.AddSharedProfile(pc[1], "s1"))
        assertEquals(emptyList<SharedProfile>(), added.onlyOnPc(pc))
        assertEquals("絵" to SiteId.Pommu, added.profileOf(added.columns.single())!!.name to added.columns.single().site)
    }

    private fun hex(s: String) = s.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    @Test fun theBytesMatchTheWindowsSide() {
        val sample = Json.parseToJsonElement(fixtures.resolve("wire.json").readText()).jsonObject
        fun bytes(name: String) = hex(sample[name]!!.jsonPrimitive.content)
        fun frames(name: String) = sample[name]!!.jsonArray.map { hex(it.jsonPrimitive.content) }
        val (key, mine) = bytes("key") to bytes("phone_random")
        assertArrayEquals(bytes("hello"), Wire.hello(key, mine))
        val channel = Wire.open(key, mine, bytes("here"))!!
        val plain = listOf("一覧".toByteArray(), ByteArray(0))
        for ((p, f) in plain zip frames("up")) assertArrayEquals(f, ByteArrayOutputStream().also { channel.send(it, p) }.toByteArray())
        for ((p, f) in plain zip frames("down")) assertArrayEquals(p, channel.receive(ByteArrayInputStream(f)))
        assertThrows(IOException::class.java) { channel.receive(ByteArrayInputStream(frames("down")[0])) } // 同じものをもう一度
        assertNull(Wire.open(key, Wire.random(), bytes("here")))
        assertNull(Wire.open(ByteArray(32), mine, bytes("here")))
    }

    private val key = Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32) { 7 })

    @Test fun onlyOurCodeIsRead() {
        assertEquals(Pairing(47615, key, listOf("192.168.1.2")), Pairing.parse("snacchi-sync:1:47615:$key:192.168.1.2,evil.example"))
        assertNotNull(Pairing.parse("snacchi-sync:1:47615:$key:"))
        for (bad in listOf("https://example.com/", "snacchi-sync:2:47615:$key:", "snacchi-sync:1:0:$key:", "snacchi-sync:1:47615:abc:", "")) assertNull(bad, Pairing.parse(bad))
    }

    @Test fun afterAMissItRestsFor15Minutes() {
        val missed = Pairing(1, key, emptyList(), missedAt = 1000)
        assertTrue(Pairing(1, key, emptyList()).mayLook(1000))
        assertFalse(missed.mayLook(1000))
        assertFalse(missed.mayLook(1000 + 15 * 60 - 1))
        assertTrue(missed.mayLook(1000 + 15 * 60))
        assertTrue(missed.mayLook(500)) // 時計を戻した
    }

    private val loopback = InetAddress.getByName("127.0.0.1") as Inet4Address

    @Test fun nothingIsSentOutsideTheNetwork() {
        fun targets(prefix: Int, vararg hosts: String) = Lan(InetAddress.getByName("192.168.1.20") as Inet4Address, prefix, { DatagramSocket() }, { Socket() }).targets(hosts.toList()).map { it.hostAddress }
        assertEquals(listOf("192.168.1.2", "192.168.1.255"), targets(24, "192.168.1.2", "10.0.0.1", "8.8.8.8"))
        assertEquals(listOf("192.168.3.255"), targets(22))
    }

    /** `answers` が偽なら、呼びかけを数えるだけで返事をしない */
    private fun pc(answers: Boolean, look: (port: Int, seen: AtomicInteger) -> Unit) {
        val seen = AtomicInteger()
        DatagramSocket(0, loopback).use { socket ->
            val thread = Thread {
                val packet = DatagramPacket(ByteArray(100), 100)
                while (true) {
                    try {
                        socket.receive(packet)
                    } catch (_: IOException) {
                        return@Thread
                    }
                    seen.incrementAndGet()
                    // 鍵を持たない相手の返事
                    if (answers) socket.send(DatagramPacket(ByteArray(Wire.GREETING), Wire.GREETING, packet.socketAddress))
                }
            }.apply { start() }
            look(socket.localPort, seen)
            socket.close()
            thread.join()
        }
    }

    @Test fun itStopsLookingAfterAFewSecondsAndStaysQuiet() {
        for (answers in listOf(false, true)) pc(answers) { port, seen ->
            // 127.0.0.1/32 なので、呼びかける相手は 1 つだけになる
            val lan = Lan(loopback, 32, { DatagramSocket() }, { Socket() })
            val started = System.nanoTime()
            assertNull(SyncClient(lan, Pairing(port, key, listOf("127.0.0.1"))).find())
            assertTrue((System.nanoTime() - started) / 1_000_000 in 2900..4500)
            assertEquals(3, seen.get())
            Thread.sleep(2000)
            assertEquals(3, seen.get())
        }
    }

    /** 1 回だけ、鍵の合う返事をしてから `answer` を送る PC */
    private fun answering(answer: String, ask: (SyncClient) -> Unit) = ServerSocket(0, 1, loopback).use { server ->
        val secret = ByteArray(32) { 7 }
        val thread = Thread {
            server.accept().use { s ->
                val input = DataInputStream(s.getInputStream())
                val theirs = ByteArray(Wire.GREETING).also(input::readFully).copyOfRange(4, 20)
                val mine = Wire.random()
                s.getOutputStream().write("SNC1".toByteArray() + mine + Wire.mac(Wire.mac(secret, "auth".toByteArray()), "here".toByteArray(), theirs, mine))
                input.readFully(ByteArray(input.readInt()))
                // PC から見ると、送る鍵と受ける鍵が逆になる
                Channel(Wire.mac(secret, "down".toByteArray(), theirs, mine), Wire.mac(secret, "up".toByteArray(), theirs, mine)).send(s.getOutputStream(), answer.toByteArray())
            }
        }.apply { start() }
        ask(SyncClient(Lan(loopback, 32, { DatagramSocket() }, { Socket() }), Pairing(server.localPort, key, listOf("127.0.0.1"))))
        thread.join()
    }

    private val request = Request(1, "Pixel", "1.4.0", emptyList(), emptyList(), emptyList())

    @Test fun anAnswerThatCannotBeReadStillTellsThePcVersion() {
        for ((answer, version) in listOf("""{"type":"unreadable","version":"1.5.0"}""" to "1.5.0", """{"type":"merged","posts":"new shape"}""" to "")) answering(answer) { client ->
            client.connect(loopback).use { assertEquals(version, assertThrows(Unreadable::class.java) { it.ask(request) }.pcVersion) }
        }
    }

    @Test fun aPcOnAnotherVersionCanStillSync() {
        for ((extra, version) in listOf("" to "", ""","version":"1.5.0"""" to "1.5.0")) answering("""{"type":"merged","name":"PC","posts":[],"deleted":[],"want":[]$extra}""") { client ->
            val answer = client.connect(loopback).use { it.ask(request) }
            assertEquals(version, answer.pcVersion)
            assertNull((answer.reply as Reply.Merged).profiles) // 1.3.1 までの PC は送らない
        }
    }

    @Test fun theOlderSideIsToldToUpdate() {
        val phone = Version(1, 4, 0)
        assertNull(versionGap("1.4.0", phone))
        assertNull(versionGap("?", phone))
        assertTrue(versionGap("1.10.0", phone)!!.endsWith("スマホの snacchi を更新してください"))
        for (old in listOf("", "1.3.9")) assertTrue(versionGap(old, phone)!!.endsWith("PC の snacchi を更新してください"))
    }
}
