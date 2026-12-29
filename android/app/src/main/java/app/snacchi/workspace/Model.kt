package app.snacchi.workspace

import app.snacchi.Lang
import app.snacchi.Langs
import app.snacchi.site.httpUrl
import app.snacchi.tr
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.KeepGeneratedSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonObject
import java.net.URLEncoder

/** 対象のサイト。ホストなどの値は `desktop/src-tauri/src/workspace/site.rs` と同じで、`adapters/fixtures/sites.json` で突き合わせる */
@Serializable
enum class SiteId(
    val id: String,
    private val nameJa: String,
    val mono: String,
    /** 最初に開く URL。`Web` は `Column.home` が持つ */
    val home: String?,
    val navigationHosts: List<String>,
    val postHost: String,
    /** `*.` で始まるものは、そのサブドメイン */
    val mediaHosts: List<String>,
    val loginEntrances: List<LoginEntrance> = emptyList(),
    /** `navigationHosts` のサブドメインのうち、サイトの外として扱うもの */
    val outsideHosts: List<String> = emptyList(),
    /** メディアの取得で、転送についていってよいホスト（サブドメインも含む） */
    val mediaRedirectHosts: List<String> = emptyList(),
    private val nameEn: String = nameJa,
    /** 検索のページの URL の、言葉の前まで。確かめられないサイトは null */
    val searchPrefix: String? = null,
    /** 検索のページの URL の、言葉のあと。くるっぷは、検索オプションを何も変えずに検索したときの値 */
    val searchSuffix: String = "",
) {
    @SerialName("x")
    X("x", "X", "X", "https://x.com/home", listOf("x.com", "twitter.com"), "x.com", listOf("pbs.twimg.com", "video.twimg.com"), searchPrefix = "https://x.com/search?q="),

    @SerialName("bluesky")
    Bluesky(
        "bluesky", "Bluesky", "B", "https://bsky.app/", listOf("bsky.app"), "bsky.app", listOf("cdn.bsky.app", "bsky.social", "video.bsky.app"),
        outsideHosts = listOf("go.bsky.app"), mediaRedirectHosts = listOf("host.bsky.network", "r2.cloudflarestorage.com", "video.cdn.bsky.app"),
        searchPrefix = "https://bsky.app/search?q=",
    ),

    @SerialName("pommu")
    Pommu(
        "pommu", "Pommu", "P", "https://ch.dlsite.com/pommu/",
        listOf("ch.dlsite.com", "www.dlsite.com", "login.dlsite.com"), "ch.dlsite.com", listOf("ch.dlsite.com"), searchPrefix = "https://ch.dlsite.com/pommu/search?word=",
    ),

    @SerialName("chiact")
    Chiact(
        "chiact", "Chiact", "C", "https://chiact.net/home", listOf("chiact.net"), "chiact.net", listOf("cdn.private.chiact.net"),
        listOf(LoginEntrance("accounts.clip-studio.com"), LoginEntrance("accounts.google.com"), LoginEntrance("x.com", "/i/oauth2/")),
        searchPrefix = "https://chiact.net/search?tab=content&keyword=",
    ),

    @SerialName("mixi2")
    Mixi2(
        "mixi2", "mixi2", "m", "https://mixi.social/home", listOf("mixi.social"), "mixi.social", listOf("media.mixi.social"),
        listOf(LoginEntrance("mixi.com")), outsideHosts = listOf("support.mixi.social"),
        searchPrefix = "https://mixi.social/search/posts?q=",
    ),

    @SerialName("crepu")
    Crepu(
        "crepu", "くるっぷ", "ぷ", "https://crepu.net/", listOf("crepu.net"), "crepu.net", emptyList(),
        outsideHosts = listOf("terms.crepu.net"), nameEn = "Crepu",
        searchPrefix = "https://crepu.net/search?text=", searchSuffix = "&or=false&fuzzy=false&sort=0&post=11111",
    ),

    /** Misskey のサーバーは、1 つずつ別のサイトとして足す。アダプタの中身は共通（`adapters/src/misskey/`）。検索は、言葉が欄に入るだけで、ボタンは利用者が押す */
    @SerialName("misskey_io")
    MisskeyIo(
        "misskey_io", "Misskey.io", "M", "https://misskey.io/", listOf("misskey.io"), "misskey.io",
        listOf("media.misskeyusercontent.jp", "media.misskeyusercontent.com", "proxy.misskeyusercontent.jp"),
        outsideHosts = listOf("go.misskey.io"), searchPrefix = "https://misskey.io/search?q=",
    ),

    /** ログインは Instagram のアカウント。投稿の中の Instagram へのリンクは外で開くので、入口はログインのページだけ */
    @SerialName("threads")
    Threads(
        "threads", "Threads", "T", "https://www.threads.com/", listOf("threads.com", "threads.net"), "www.threads.com", listOf("*.cdninstagram.com", "*.fbcdn.net"),
        listOf(LoginEntrance("instagram.com", "/threads/sso/"), LoginEntrance("instagram.com", "/oauth/"), LoginEntrance("instagram.com", "/accounts/login/")),
        outsideHosts = listOf("l.threads.com"), searchPrefix = "https://www.threads.com/search?q=",
    ),

    /** 利用者が URL を指定したカラム。サイト専用の機能は使わない */
    @SerialName("web")
    Web("web", "Web", "W", null, emptyList(), "", emptyList()),
    ;

    val label: String get() = tr(nameJa, nameEn)

    /** `query` の検索のページ。決まりは Windows 版（`site.rs`）と同じで、`adapters/fixtures/searches.json` で突き合わせる */
    fun searchUrl(query: String): String? {
        val words = query.trim().ifEmpty { return null }
        return searchPrefix?.let { it + URLEncoder.encode(words, "UTF-8").replace("+", "%20") + searchSuffix }
    }

    /** このサイトの検索のページか。言葉は問わない */
    fun isSearchPage(url: String): Boolean = searchPrefix != null && url.substringBefore('#').substringBefore('?') == searchPrefix.substringBefore('?')

    /** 新着を数えられるサイトか */
    val countsNew: Boolean get() = unavailableNotify == null && this != Web

    /** 新着を数えられないので、使えないと灰色で出す通知の項目 */
    val unavailableNotify: String? get() = if (this == Mixi2) tr("新着の通知（mixi2 では使えません）", "Notifications (not available for mixi2)") else null

    /** 長押しのメニューに、使えないと灰色で出す項目。空なら、すべて使える。あるサイトで使える保存は、1 つずつだけ */
    val unavailableActions: List<String> get() = if (this == Mixi2) listOf(tr("すべての画像を保存（mixi2 では使えません）", "Save all images (not available for mixi2)")) else emptyList()

    /** いいねした投稿のメディアを保存する項目に添える文字。null なら使えない。決まりは `columnView.ts` と同じ */
    val saveLikedLabel: String? get() = when (this) {
        X, Bluesky, Threads -> tr("いいねした画像・動画を保存", "Save liked images and videos")
        Pommu -> tr("いいねした画像を保存", "Save liked images")
        Chiact -> tr("リアクションした画像を保存", "Save images I react to")
        MisskeyIo -> tr("リアクションした画像・動画を保存", "Save images and videos I react to")
        Mixi2, Crepu, Web -> null
    }

    /** いいねした投稿を続けて保存するときの、ファイルごとの間隔。X と Threads に Bot と判断されないように */
    val likedSaveIntervalMs: Long get() = if (this == X || this == Threads) 3000 else 0

    /** 新着として、サイト自身が「通知」に付ける未読の数を使うか。ほかのサイトは一覧の新しい投稿を数えるので、自動更新がないと新着が分からない */
    val countsOwnUnread: Boolean get() = this in setOf(X, Bluesky, Crepu, MisskeyIo, Threads)

    /** 新着の数のバッジ */
    fun newsBadge(count: Int): String = if (countsOwnUnread) tr("通知 $count", "$count unread") else tr("新着 $count", "$count new")
}

/** ログインの入口。サイトのホストの外にあるが、カラムの中で開く */
data class LoginEntrance(val host: String, val pathPrefix: String = "")

@Serializable
enum class Theme {
    @SerialName("light") Light,
    @SerialName("dark") Dark,
    @SerialName("system") System,
}

/** 設定で選ぶ言語。新しい版が足した知らない言語があっても、設定全体が読めなくならないように、`System` として読む */
@Serializable(with = LanguageJson::class)
enum class Language(val id: String) { Ja("ja"), En("en"), System("system") }

object LanguageJson : KSerializer<Language> {
    override val descriptor = PrimitiveSerialDescriptor("Language", PrimitiveKind.STRING)
    override fun serialize(encoder: Encoder, value: Language) = encoder.encodeString(value.id)
    override fun deserialize(decoder: Decoder): Language = decoder.decodeString().let { id -> Language.entries.find { it.id == id } ?: Language.System }
}

@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = ColumnJson::class)
data class Column(
    val id: String,
    val site: SiteId,
    val profile: String,
    val url: String,
    /** 追加するときに指定した URL。`SiteId.Web` だけが持つ。ほかのサイトでは書き出さない（この項目を知らない古い版でも、設定を読めるように） */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val home: String? = null,
    /** 起動したときと「ホーム」で開くページ。利用者が選んだときだけ持つ。`home` を使い回さない理由は `model.rs` */
    @SerialName("start_url") @EncodeDefault(EncodeDefault.Mode.NEVER) val startUrl: String? = null,
    /** 利用者が選んだアイコン（`ColumnIcon.kt`）。サイトのマークの代わりに出す */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val icon: String? = null,
    @SerialName("width_px") val widthPx: Int = COLUMN_WIDTH_DEFAULT,
    /** サイトの拡大率（%） */
    @SerialName("zoom_percent") val zoomPercent: Int = ZOOM_DEFAULT,
    @SerialName("auto_refresh_secs") val autoRefreshSecs: Int? = null,
    val notify: Boolean = false,
    /** いいねした投稿の画像と動画を保存する。使えるサイトは `SiteId.saveLikedLabel` */
    @SerialName("save_liked") @EncodeDefault(EncodeDefault.Mode.NEVER) val saveLiked: Boolean = false,
    /** どのセットのカラムか。保存ファイルになければ、読み込むときに今のセットにする */
    val set: String = "",
    /** 新しい版が書いた、この版の知らない項目。消さずに書き戻す */
    val unknown: JsonObject = JsonObject(emptyMap()),
) {
    /** 「ホーム」で開く URL */
    val homeUrl: String get() = startUrl ?: site.home ?: home.orEmpty()

    val canNotify: Boolean get() = site.countsNew && (site.countsOwnUnread || autoRefreshSecs != null)

    /** 新着を通知するカラム。アプリが裏に回っても止めない */
    val notifies: Boolean get() = notify && canNotify

    /** 同じ新着を数えるカラムか。サイト自身の未読の数はアカウントに 1 つで、ほかのサイトは開いているページごとに違う */
    fun hasSameNews(other: Column): Boolean = site == other.site && profile == other.profile && (site.countsOwnUnread || url == other.url)

    /** 自動更新で同じところに負担をかけるカラムをまとめる単位。URL を指定したカラムは、サイトがそれぞれ違うのでホスト名で分ける */
    private val refreshTarget: String get() = home?.let(::httpUrl)?.host?.lowercase()?.removePrefix("www.") ?: site.id

    /**
     * カラムを、たくさん更新しているか。1 分ごとか、一緒に動く同じサイトのカラムが 3 つ以上のとき。決まりは `columnView.ts` と同じ。
     * 別のセットの自動更新だけのカラムは、止まっているので数えない
     */
    fun refreshesOften(all: List<Column>): Boolean {
        val secs = autoRefreshSecs ?: return false
        return secs <= 60 || all.count { it.refreshTarget == refreshTarget && it.autoRefreshSecs != null && (it.set == set || it.notify) } >= 3
    }

    /** アプリが表にある間、見えていなくても動かし続けるカラム */
    val pinned: Boolean get() = autoRefreshSecs != null || notify
}

@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = ProfileJson::class)
data class Profile(
    val id: String,
    val name: String,
    val site: SiteId,
    /** 新しい版が書いた、この版の知らない項目。消さずに書き戻す */
    val unknown: JsonObject = JsonObject(emptyMap()),
)

/** 通知を止める時間帯。時刻は 0:00 からの分（0〜1439）。オフの間も、時刻は覚えておく */
@Serializable
data class QuietHours(
    val on: Boolean = false,
    @SerialName("start_mins") val startMins: Int = 23 * 60,
    @SerialName("end_mins") val endMins: Int = 7 * 60,
) {
    /** 終わりの時刻は含まない。始まりのほうが遅ければ夜をまたぎ、同じなら 1 日中 */
    fun contains(nowMins: Int): Boolean =
        on && if (startMins < endMins) nowMins in startMins..<endMins else nowMins >= startMins || nowMins < endMins
}

@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = SettingsJson::class)
data class Settings(
    @SerialName("save_root") val saveRoot: String = "",
    @SerialName("filename_template") val filenameTemplate: String = "{account}_{mediaId}",
    @SerialName("suspend_after_secs") val suspendAfterSecs: Int = 5 * 60,
    @SerialName("discard_after_secs") val discardAfterSecs: Int = 30 * 60,
    val theme: Theme = Theme.System,
    @SerialName("quiet_hours") val quietHours: QuietHours = QuietHours(),
    val language: Language = Language.System,
    /** 新しい版が書いた、この版の知らない項目。消さずに書き戻す */
    val unknown: JsonObject = JsonObject(emptyMap()),
)

/** セットを使っていないときの、ただ 1 つのセットの名前 */
fun defaultSetName(lang: Lang): String = lang.either("セット 1", "Set 1")

/** カラムの並びに名前を付けたもの。画面に並ぶのは、今のセットのカラムだけ */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = ColumnSetJson::class)
data class ColumnSet(
    val id: String = "s1",
    val name: String = defaultSetName(Langs.now),
    /** 新しい版が書いた、この版の知らない項目。消さずに書き戻す */
    val unknown: JsonObject = JsonObject(emptyMap()),
)

/** 保存する形は Windows 版の `workspace.json` と同じ。ファイルとの間は `workspaceFrom` と `toFile` を通す */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = WorkspaceFields::class)
data class Workspace(
    /** すべてのセットのカラムが入る。セットを知らない古い版は、全部を並べて出す */
    val columns: List<Column> = emptyList(),
    /** 1 つ以上ある */
    val sets: List<ColumnSet> = listOf(ColumnSet()),
    /** 画面に出しているセット。`sets` のどれか */
    @SerialName("current_set") val currentSet: String = "s1",
    val profiles: List<Profile> = emptyList(),
    @SerialName("profile_seq") val profileSeq: Int = 0,
    val settings: Settings = Settings(),
    /** 知らないサイトのカラムとプロファイル */
    @Transient val kept: Kept = Kept(),
    /** 新しい版が書いた、この版の知らない項目。消さずに書き戻す */
    val unknown: JsonObject = JsonObject(emptyMap()),
) {
    /** 画面に並べるカラム */
    val shown: List<Column> get() = columns.filter { it.set == currentSet }

    /** セットを使っていないか。このときは、保存ファイルと書き出すファイルにセットのことを書かない */
    val hasOnlyTheDefaultSet: Boolean get() = sets.size == 1 && Lang.entries.any { sets[0].name == defaultSetName(it) } && sets[0].unknown.isEmpty()

    fun profileOf(column: Column): Profile? = profiles.find { it.id == column.profile }

    /**
     * セットに入れられる、ほかのセットのカラムと、どのセットにもカラムのないプロファイル（セットは null）。
     * 閉じた `SiteId.Web` は開く URL が残っていないので入れない。決まりは `columnView.ts` と同じ
     */
    fun reusable(set: String): List<Pair<ColumnSet?, List<Reusable>>> {
        val others = sets.filter { it.id != set }.map { s -> s to columns.filter { it.set == s.id }.mapNotNull { c -> profileOf(c)?.let { Reusable(it, c) } } }
        val closed = profiles.filter { p -> p.site != SiteId.Web && columns.none { it.profile == p.id } }.map { Reusable(it, null) }
        return (others + (null to closed)).filter { it.second.isNotEmpty() }
    }
}

/** セットに入れ直せるもの。`column` があればそのコピー、なければ、カラムを閉じたプロファイル */
data class Reusable(val profile: Profile, val column: Column?) {
    val key: String get() = column?.id ?: profile.id
}

object ColumnJson : KeepUnknown<Column>(Column.generatedSerializer())
object ColumnSetJson : KeepUnknown<ColumnSet>(ColumnSet.generatedSerializer())
object ProfileJson : KeepUnknown<Profile>(Profile.generatedSerializer())
object SettingsJson : KeepUnknown<Settings>(Settings.generatedSerializer())
object WorkspaceFields : KeepUnknown<Workspace>(Workspace.generatedSerializer())

const val COLUMN_WIDTH_MIN = 240
const val COLUMN_WIDTH_MAX = 960
const val COLUMN_WIDTH_DEFAULT = 380
const val ZOOM_MIN = 50
const val ZOOM_MAX = 300
const val ZOOM_DEFAULT = 100

/**
 * まとめて検索で、はじめに選んでおくカラム。同じアカウントで同じ検索を繰り返さないように、サイトとアカウントの組ごとに 1 つ。
 * 検索に使っているカラムを優先する。決まりは `SearchDialog.tsx` と同じ
 */
fun searchDefaults(columns: List<Column>): Set<String> =
    columns.groupBy { it.site to it.profile }.values.map { mine -> (mine.find { it.site.isSearchPage(it.url) } ?: mine.first()).id }.toSet()
