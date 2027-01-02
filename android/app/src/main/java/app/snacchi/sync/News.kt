package app.snacchi.sync

import java.io.Closeable
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.SocketException
import kotlin.math.abs

/**
 * snacchi を開いている間、PC で変わった知らせを待つ。`heard` は別のスレッドで呼ぶ。
 * 知らせはきっかけだけで、中身は持たない。鍵の合わないもの、古いもの、同じものの 2 回目は使わない
 */
class News(private val key: () -> ByteArray?, private val now: () -> Long, private val heard: () -> Unit) : Closeable {
    private val socket = try {
        DatagramSocket(PORT)
    } catch (_: SocketException) {
        DatagramSocket(0) // ほかのアプリが使っている
    }
    val port: Int = socket.localPort

    init {
        Thread({ listen() }, "news").apply { isDaemon = true }.start()
    }

    private fun listen() {
        var last = byteArrayOf()
        var lastAt = 0L
        while (true) {
            val packet = DatagramPacket(ByteArray(Wire.GREETING + 1), Wire.GREETING + 1)
            try {
                socket.receive(packet)
            } catch (_: IOException) {
                return // 閉じた
            }
            val news = packet.data.copyOf(packet.length)
            val at = key()?.let { Wire.newsAt(it, news) } ?: continue
            if (abs(now() - at) > MAX_GAP_SECS || at < lastAt || news.contentEquals(last)) continue
            last = news
            lastAt = at
            heard()
        }
    }

    override fun close() = socket.close()

    private companion object {
        /** PC と同じ番号。変わりにくいほうが、スマホの snacchi を開き直したあとも、PC の知らせが届く */
        const val PORT = 47615

        /** PC が時計のずれで断るのと同じ */
        const val MAX_GAP_SECS = 5 * 60
    }
}
