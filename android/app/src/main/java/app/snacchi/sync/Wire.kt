package app.snacchi.sync

import java.io.DataInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.security.GeneralSecurityException
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * PC との通信の形（docs/architecture.md §4.11）。Windows 版の `wire.rs` と同じで、`adapters/fixtures/sync/wire.json` で突き合わせる。
 * スマホから `hello` を送り、PC が `here` を返す。PC で何かを変えたときは、開いているスマホに `news` が届く。どれも、QR コードで渡した鍵を持つ証明が付いている。
 */
object Wire {
    private val MAGIC = "SNC1".toByteArray()
    private const val RANDOM = 16
    const val GREETING = 4 + RANDOM + 32

    fun random(): ByteArray = ByteArray(RANDOM).also(SecureRandom()::nextBytes)

    internal fun mac(key: ByteArray, vararg parts: ByteArray): ByteArray =
        Mac.getInstance("HmacSHA256").run {
            init(SecretKeySpec(key, "HmacSHA256"))
            parts.forEach(::update)
            doFinal()
        }

    private fun proof(key: ByteArray, label: String, vararg parts: ByteArray) = mac(mac(key, "auth".toByteArray()), label.toByteArray(), *parts)

    fun hello(key: ByteArray, mine: ByteArray): ByteArray = MAGIC + mine + proof(key, "hello", mine)

    /** つないだ PC からの知らせなら、送られた時刻（UNIX 時間の秒） */
    fun newsAt(key: ByteArray, news: ByteArray): Long? {
        if (news.size != GREETING || !news.copyOf(4).contentEquals(MAGIC)) return null
        val stamp = news.copyOfRange(4, 4 + RANDOM)
        if (!MessageDigest.isEqual(proof(key, "news", stamp), news.copyOfRange(4 + RANDOM, GREETING))) return null
        return ByteBuffer.wrap(stamp).getLong()
    }

    /** 同じ鍵を持つ PC の返事なら、このあとの通信に使う鍵を作る */
    fun open(key: ByteArray, mine: ByteArray, here: ByteArray): Channel? {
        if (here.size != GREETING || !here.copyOf(4).contentEquals(MAGIC)) return null
        val theirs = here.copyOfRange(4, 4 + RANDOM)
        if (!MessageDigest.isEqual(proof(key, "here", mine, theirs), here.copyOfRange(4 + RANDOM, GREETING))) return null
        return Channel(mac(key, "up".toByteArray(), mine, theirs), mac(key, "down".toByteArray(), mine, theirs))
    }
}

/** 暗号化した通信。鍵は通信のたびに変わり、同じ番号は 2 回使わない */
class Channel(up: ByteArray, down: ByteArray) {
    private val up = SecretKeySpec(up, "AES")
    private val down = SecretKeySpec(down, "AES")
    private var sent = 0L
    private var received = 0L

    private fun cipher(mode: Int, key: SecretKeySpec, count: Long) =
        Cipher.getInstance("AES/GCM/NoPadding").apply { init(mode, key, GCMParameterSpec(128, ByteBuffer.allocate(12).putInt(0).putLong(count).array())) }

    fun send(to: OutputStream, plain: ByteArray) {
        val data = cipher(Cipher.ENCRYPT_MODE, up, sent++).doFinal(plain)
        to.write(ByteBuffer.allocate(4 + data.size).putInt(data.size).put(data).array())
        to.flush()
    }

    fun receive(from: InputStream): ByteArray {
        val input = DataInputStream(from)
        val size = input.readInt()
        if (size !in 16..MAX_FRAME) throw IOException("size $size")
        val data = ByteArray(size).also(input::readFully)
        return try {
            cipher(Cipher.DECRYPT_MODE, down, received++).doFinal(data)
        } catch (e: GeneralSecurityException) {
            throw IOException(e)
        }
    }

    private companion object {
        const val MAX_FRAME = 16 * 1024 * 1024
    }
}
