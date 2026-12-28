package app.snacchi.workspace

import java.text.Normalizer

/** 投稿の文字数。数え方は Windows 版（`postLength.ts`）と同じで、`adapters/fixtures/post-lengths.json` で突き合わせる */
data class PostLength(val used: Int, val max: Int)

private val URLS = Regex("https?://([!-.0->@-~]+)([!-~]*)")

/** 前の文字につながるもの：異体字、囲み、結合文字、濁点、肌の色、地域の旗の印 */
private fun joins(c: Int) = c in 0x300..0x36f || c == 0x200d || c == 0x20e3 || c == 0x3099 || c == 0x309a || c in 0xfe00..0xfe0f || c in 0x1f3fb..0x1f3ff || c in 0xe0020..0xe007f
private fun isRegion(c: Int) = c in 0x1f1e6..0x1f1ff

/** 見た目の 1 文字ずつに分ける */
private fun letters(text: String): List<List<Int>> {
    val out = mutableListOf<MutableList<Int>>()
    Normalizer.normalize(text, Normalizer.Form.NFC).replace(Regex("\\r\\n?"), "\n").codePoints().forEach { c ->
        val last = out.lastOrNull()
        val flag = isRegion(c) && last?.size == 1 && isRegion(last[0])
        if (last != null && (joins(c) || last.last() == 0x200d || flag)) last += c else out += mutableListOf(c)
    }
    return out
}

/** X の決まり（twitter-text）：欧文は 1、日本語などは 2、絵文字は 1 つで 2 */
private fun xWeight(letter: List<Int>): Int =
    if (letter.any { it >= 0x1f000 || it == 0xfe0f || it == 0x20e3 }) 2
    else letter.sumOf { c -> (if (c <= 4351 || c in 8192..8205 || c in 8208..8223 || c in 8242..8247) 1 else 2).toInt() }

private fun measure(text: String, url: (host: String, path: String) -> Int, weigh: (List<Int>) -> Int): Int {
    var used = 0
    val rest = URLS.replace(text) {
        val (host, path) = it.destructured
        used += url(host, if (path == "/") "" else path)
        "\u0000" // 前後の文字がつながらないように
    }
    return used + letters(rest).sumOf { if (it[0] == 0) 0 else weigh(it) }
}

/** 上限が分かっていて、文を投稿欄に入れられるサイトの文字数。ほかは null */
fun postLength(site: SiteId, text: String): PostLength? = when (site) {
    SiteId.X -> PostLength(measure(text, { _, _ -> 23 }, ::xWeight), 280)
    SiteId.Bluesky -> PostLength(measure(text, { host, path -> host.length + if (path.length > 15) 16 else path.length }, { 1 }), 300)
    else -> null
}
