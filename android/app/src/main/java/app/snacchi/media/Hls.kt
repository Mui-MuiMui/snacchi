package app.snacchi.media

import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMuxer
import app.snacchi.tr
import java.io.File
import java.io.FileDescriptor
import java.net.URI
import java.nio.ByteBuffer

/**
 * HLS（`.m3u8`）で配られる動画の保存（mixi2）。断片（MPEG-TS）をつないだものを、mp4 に詰め替える。
 * 読むのは、断片が並ぶだけの単純なプレイリスト。決まりは Windows 版（`hls.rs`）と同じで、`adapters/fixtures/hls-cases.json` で突き合わせる
 */
object Hls {
    private const val MAX_SEGMENTS = 2000

    /** 断片を並べるだけでは再生できないもの */
    private val UNSUPPORTED = listOf("#EXT-X-STREAM-INF", "#EXT-X-KEY", "#EXT-X-MAP", "#EXT-X-BYTERANGE")

    fun isPlaylist(url: String) = url.substringBefore('?').endsWith(".m3u8")

    /** 断片の URL。プレイリストと同じホストの https だけ。扱えない形なら null */
    fun segments(playlist: String, text: String): List<String>? {
        val lines = text.lines().map { it.trim() }.filter { it.isNotEmpty() }
        if (lines.firstOrNull() != "#EXTM3U" || "#EXT-X-ENDLIST" !in lines) return null
        if (lines.any { l -> UNSUPPORTED.any(l::startsWith) }) return null
        val base = URI(playlist)
        val urls = lines.filter { !it.startsWith("#") }.map { line ->
            val url = runCatching { base.resolve(line) }.getOrNull() ?: return null
            if (url.scheme != base.scheme || url.host != base.host || url.port != base.port) return null
            url.toString()
        }
        return urls.takeIf { it.size in 1..MAX_SEGMENTS }
    }

    /** 映像と音声は作り直さない。読めない形なら例外 */
    fun toMp4(ts: File, out: FileDescriptor) {
        val extractor = MediaExtractor()
        try {
            extractor.setDataSource(ts.path)
            val muxer = MediaMuxer(out, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
            try {
                val tracks = (0 until extractor.trackCount).mapNotNull { i ->
                    val format = extractor.getTrackFormat(i)
                    val mime = format.getString(MediaFormat.KEY_MIME).orEmpty()
                    if (!mime.startsWith("video/") && !mime.startsWith("audio/")) return@mapNotNull null
                    extractor.selectTrack(i)
                    i to muxer.addTrack(format)
                }.toMap()
                check(tracks.isNotEmpty()) { tr("映像がありません", "no video found") }
                muxer.start()
                copy(extractor, muxer, tracks)
                muxer.stop()
            } finally {
                muxer.release()
            }
        } finally {
            extractor.release()
        }
    }

    private fun copy(extractor: MediaExtractor, muxer: MediaMuxer, tracks: Map<Int, Int>) {
        var buffer = ByteBuffer.allocate(1 shl 20)
        val info = MediaCodec.BufferInfo()
        while (extractor.sampleTrackIndex >= 0) {
            val size = extractor.sampleSize.toInt()
            if (size > buffer.capacity()) buffer = ByteBuffer.allocate(size)
            val read = extractor.readSampleData(buffer, 0)
            val key = extractor.sampleFlags and MediaExtractor.SAMPLE_FLAG_SYNC != 0
            info.set(0, read, extractor.sampleTime, if (key) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
            muxer.writeSampleData(tracks.getValue(extractor.sampleTrackIndex), buffer, info)
            extractor.advance()
        }
    }
}
