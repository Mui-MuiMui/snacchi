package app.snacchi.update

import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json

/** リリースの読み方。決まりは docs/release.md。Windows 版の `update/release.rs` と同じで、`update-cases.json` で突き合わせる */
object Release {
    const val APK = "snacchi.apk"
    const val SUMS = "SHA256SUMS.txt"
    const val LATEST = "https://api.github.com/repos/Mui-MuiMui/snacchi/releases/latest"

    @Serializable
    private data class Body(val tag_name: String, val draft: Boolean = false, val prerelease: Boolean = false, val assets: List<Asset>)

    @Serializable
    private data class Asset(val name: String)

    private val json = Json { ignoreUnknownKeys = true }

    /** GitHub の `releases/latest` の応答から、更新できる新しい版を取り出す。`file` はこの OS のファイル */
    fun newer(text: String, current: Version, file: String): Version? {
        val r = try {
            json.decodeFromString<Body>(text)
        } catch (_: SerializationException) {
            return null
        }
        if (r.draft || r.prerelease || !r.tag_name.startsWith("v")) return null
        val names = r.assets.map { it.name }
        return Version.parse(r.tag_name.drop(1))?.takeIf { it > current && file in names && SUMS in names }
    }

    /** 応答に書かれた URL は使わず、このリポジトリの決まった場所を組み立てる */
    fun assetUrl(version: Version, file: String) = "https://github.com/Mui-MuiMui/snacchi/releases/download/v$version/$file"

    /** `SHA256SUMS.txt` から `file` の行の hash を取り出す */
    fun checksum(sums: String, file: String): String? = sums.lines().firstNotNullOfOrNull { line ->
        LINE.matchEntire(line)?.takeIf { it.groupValues[2] == file }?.groupValues?.get(1)?.lowercase()
    }

    private val LINE = Regex("([0-9a-fA-F]{64}) {2}(.+)")
}

data class Version(val major: Int, val minor: Int, val patch: Int) : Comparable<Version> {
    override fun compareTo(other: Version) = compareValuesBy(this, other, { it.major }, { it.minor }, { it.patch })
    override fun toString() = "$major.$minor.$patch"

    companion object {
        private val FORM = Regex("([0-9]{1,4})\\.([0-9]{1,4})\\.([0-9]{1,4})")

        /** `x.y.z`（数字だけ）。ほかの形は受け付けないので、そのまま URL に入れてよい */
        fun parse(s: String): Version? =
            FORM.matchEntire(s)?.destructured?.let { (x, y, z) -> Version(x.toInt(), y.toInt(), z.toInt()) }
    }
}
