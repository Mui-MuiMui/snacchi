package app.snacchi.sync

import app.snacchi.tr
import app.snacchi.update.Version
import app.snacchi.workspace.Gone
import app.snacchi.workspace.SharedProfile
import app.snacchi.workspace.SyncChoices
import java.io.Closeable
import java.io.DataInputStream
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.util.Base64
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement

/** つないだ PC。`sync.json` に置く。時刻は UNIX 時間の秒 */
@Serializable
data class Pairing(
    val port: Int,
    val key: String,
    /** 前に見つかったアドレス。最初は QR コードに入っていたもの */
    val hosts: List<String>,
    val pc: String = "",
    val syncedAt: Long? = null,
    /** 前に見つからなかった時刻。見つかったら消す */
    val missedAt: Long? = null,
    /** 前の通信で PC が名乗ったバージョン。空は、名乗らない 1.3.0 以前。1.4.0 にしてから通信していなければ null */
    val pcVersion: String? = null,
    /** 前の同期で、PC にあったプロファイル */
    val profiles: List<SharedProfile> = emptyList(),
) {
    val keyBytes: ByteArray get() = Base64.getUrlDecoder().decode(key)

    /** 自動で探してよいか。見つからなかったあとは、アプリを終了しても、しばらく探さない。時計を戻したときは待たない */
    fun mayLook(now: Long): Boolean = missedAt == null || now - missedAt !in 0 until REST_SECS

    companion object {
        const val REST_SECS = 15 * 60L

        /** QR コードの中身。snacchi のものでなければ null。形は Windows 版の `sync::code` */
        fun parse(code: String): Pairing? {
            val parts = code.split(":")
            if (parts.size != 5 || parts[0] != "snacchi-sync" || parts[1] != "1") return null
            val port = parts[2].toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
            val hosts = parts[4].split(",").filter { address(it) != null }
            return Pairing(port, parts[3], hosts).takeIf { runCatching { it.keyBytes.size == 32 }.getOrDefault(false) }
        }
    }
}

/** `192.168.1.2` の形だけを読む。名前の問い合わせはしない */
private fun address(text: String): Inet4Address? {
    val bytes = text.split(".").map { it.toIntOrNull()?.takeIf { n -> n in 0..255 } ?: return null }
    return if (bytes.size == 4) InetAddress.getByAddress(ByteArray(4) { bytes[it].toByte() }) as Inet4Address else null
}

/** いまつないでいる Wi-Fi。`mine` はこの端末のアドレス、`prefix` は同じネットワークの範囲 */
class Lan(private val mine: Inet4Address, private val prefix: Int, val udp: () -> DatagramSocket, val tcp: () -> Socket) {
    private fun bits(a: InetAddress) = a.address.fold(0) { n, b -> n shl 8 or (b.toInt() and 0xff) }
    private val mask = if (prefix == 0) 0 else -1 shl (32 - prefix)

    /** 呼びかける相手。このネットワークの外には送らない */
    fun targets(hosts: List<String>): List<InetAddress> {
        val near = hosts.mapNotNull(::address).filter { bits(it) and mask == bits(mine) and mask }
        val all = (bits(mine) or mask.inv()).let { n -> InetAddress.getByAddress(ByteArray(4) { i -> (n shr (24 - 8 * i)).toByte() }) }
        return (near + all).distinct()
    }
}

@Serializable
class Request(val now: Long, val name: String, val version: String, val posts: List<JsonElement>, val deleted: List<Gone>, val profiles: List<SharedProfile>, val sync: SyncChoices, val listen: Int?)

@Serializable
sealed interface Reply {
    @Serializable
    @SerialName("merged")
    class Merged(
        val name: String,
        val posts: List<JsonElement>,
        val deleted: List<Gone>,
        val want: List<String>,
        /** 1.3.1 までの PC は送らない */
        val profiles: List<JsonElement>? = null,
        val sync: SyncChoices? = null,
    ) : Reply

    /** 時計が合っていないので、PC は何もしなかった */
    @Serializable
    @SerialName("clock_gap")
    class ClockGap(val now: Long) : Reply
}

/** 読めない返事からも、PC のバージョンだけは読む */
@Serializable
private class Named(val version: String = "")

class Answer(val pcVersion: String, val reply: Reply)

/** PC に断られたか、返事を読めない。どちらかのバージョンが古い */
class Unreadable(val pcVersion: String) : IOException()

/** PC とバージョンが違えば、どちらを更新すればよいか。Windows 版の `sync::version_gap` と同じ決まり */
fun versionGap(pc: String, phone: Version): String? {
    val known = if (pc.isEmpty()) null else Version.parse(pc)?.takeIf { it != phone } ?: return null
    val shown = known ?: tr("1.3.0 以前", "1.3.0 or earlier")
    return if (known == null || known < phone) tr("バージョンが違います（PC：$shown、スマホ：$phone）。PC の snacchi を更新してください", "Versions don’t match (PC: $shown, phone: $phone). Update snacchi on your PC.")
    else tr("バージョンが違います（PC：$shown、スマホ：$phone）。スマホの snacchi を更新してください", "Versions don’t match (PC: $shown, phone: $phone). Update snacchi on your phone.")
}

@Serializable
private class Done(val want: List<String>)

private val SyncJson = Json { ignoreUnknownKeys = true }

/** PC を探して、一覧をやり取りする。1 回呼ぶと 1 回だけ試す。メインスレッドでは呼ばない */
class SyncClient(private val lan: Lan, private val pairing: Pairing) {
    private val key = pairing.keyBytes

    /** 数秒だけ呼びかける。呼びかけは届かないことがあるので、その間に 3 回送る。見つからなければ null */
    fun find(): InetAddress? = lan.udp().use { socket ->
        socket.broadcast = true
        val mine = Wire.random()
        val hello = Wire.hello(key, mine)
        val targets = lan.targets(pairing.hosts)
        val started = System.nanoTime()
        fun passed() = ((System.nanoTime() - started) / 1_000_000).toInt()
        var answer: InetAddress? = null
        for ((i, at) in SEND_AT_MS.withIndex()) {
            for (to in targets) runCatching { socket.send(DatagramPacket(hello, hello.size, to, pairing.port)) }
            val until = SEND_AT_MS.getOrElse(i + 1) { GIVE_UP_MS }
            check(at < until)
            while (answer == null && passed() < until) {
                val packet = DatagramPacket(ByteArray(Wire.GREETING + 1), Wire.GREETING + 1)
                socket.soTimeout = maxOf(1, until - passed())
                try {
                    socket.receive(packet)
                } catch (_: SocketTimeoutException) {
                    break
                }
                if (Wire.open(key, mine, packet.data.copyOf(packet.length)) != null) answer = packet.address
            }
            if (answer != null) break
        }
        answer
    }

    fun connect(to: InetAddress): Session {
        val socket = lan.tcp()
        try {
            socket.connect(InetSocketAddress(to, pairing.port), CONNECT_MS)
            socket.soTimeout = READ_MS
            val mine = Wire.random()
            socket.getOutputStream().write(Wire.hello(key, mine))
            val here = ByteArray(Wire.GREETING).also(DataInputStream(socket.getInputStream())::readFully)
            return Session(socket, Wire.open(key, mine, here) ?: throw IOException("key"))
        } catch (e: IOException) {
            socket.close()
            throw e
        }
    }

    class Session(private val socket: Socket, private val channel: Channel) : Closeable by socket {
        private val input = socket.getInputStream()
        private val output = socket.getOutputStream()

        fun ask(request: Request): Answer {
            channel.send(output, SyncJson.encodeToString(request).toByteArray())
            val text = channel.receive(input).decodeToString()
            val version = try {
                SyncJson.decodeFromString<Named>(text).version
            } catch (e: IllegalArgumentException) {
                throw IOException(e)
            }
            return try {
                Answer(version, SyncJson.decodeFromString<Reply>(text))
            } catch (_: IllegalArgumentException) {
                throw Unreadable(version)
            }
        }

        /** 受け取った一覧を保存し終えてから呼ぶ。PC はこれで、伝えた削除の記録を消す。続けて、足りない画像を送り合う */
        fun finish(theirWant: List<String>, myWant: List<String>, thumb: (String) -> ByteArray?, keep: (String, ByteArray) -> Unit) {
            channel.send(output, SyncJson.encodeToString(Done(myWant)).toByteArray())
            for (url in theirWant) channel.send(output, thumb(url) ?: ByteArray(0))
            for (url in myWant) channel.receive(input).let { if (it.isJpeg()) keep(url, it) }
        }

        private fun ByteArray.isJpeg() = size > 2 && this[0] == 0xff.toByte() && this[1] == 0xd8.toByte()
    }

    companion object {
        private val SEND_AT_MS = listOf(0, 600, 1500)
        const val GIVE_UP_MS = 3000
        private const val CONNECT_MS = 3000
        private const val READ_MS = 20_000
    }
}
