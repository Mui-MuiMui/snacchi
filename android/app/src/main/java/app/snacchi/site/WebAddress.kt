package app.snacchi.site

import app.snacchi.workspace.SiteId
import java.net.IDN

/** カラムの追加で入れた URL。決まりは Windows 版（`web_address.rs`）と同じで、`adapters/fixtures/web-addresses.json` で突き合わせる */
sealed interface WebAddress {
    /** 対応サイトの外のページ */
    data class Web(val url: String, val host: String) : WebAddress

    /** 対応サイトのページ。そのサイトのカラムとして追加する */
    data class Supported(val link: PostLink) : WebAddress

    data object Invalid : WebAddress

    companion object {
        private val SCHEME = Regex("^([^/?#]*)://", RegexOption.IGNORE_CASE)
        private val HOST = Regex("[a-z0-9._-]+")
        private val PARTS = Regex("([^/?#:@]+)(:\\d{1,5})?((?:/[^?#]*)?)((?:[?#].*)?)")

        /** `https://` は省ける。`http://` は https にそろえる。ほかのスキームと、URL に見えないものは受け取らない */
        fun parse(text: String): WebAddress {
            val t = text.trim()
            if (t.any(Char::isWhitespace)) return Invalid
            // 中に別の URL を含むだけのもの（`example.com/?u=https://…`）は、スキームを省いた URL
            val scheme = SCHEME.find(t)
            if (scheme != null && scheme.groupValues[1].lowercase() !in setOf("http", "https")) return Invalid
            val (rawHost, port, path, tail) = PARTS.matchEntire(t.substring(scheme?.value?.length ?: 0))?.destructured ?: return Invalid
            if ((port.drop(1).toIntOrNull() ?: 0) > 65535) return Invalid
            val host = try {
                IDN.toASCII(rawHost).lowercase()
            } catch (_: IllegalArgumentException) {
                return Invalid
            }
            if ('.' !in host || !host.matches(HOST)) return Invalid
            val url = "https://$host${port.takeIf { it != ":443" }.orEmpty()}${path.ifEmpty { "/" }}$tail"
            return PostLink.normalize(url)?.let(::Supported) ?: Web(url, host)
        }
    }
}
