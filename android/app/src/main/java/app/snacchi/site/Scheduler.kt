package app.snacchi.site

import app.snacchi.workspace.Column
import kotlin.random.Random

private const val UNREAD_SETTLES_IN_MS = 5 * 60_000L

/**
 * カラムごとの、最後に出した通知。同じカラムがいくつかのセットにあるとき、同じ新着を二重に知らせないために見る。
 * 決まりと理由は `scheduler.rs` の `Announcements` と同じ
 */
class Announcements {
    private class Told(val column: Column, val count: Int, val at: Long)

    private val last = mutableMapOf<String, Told>()

    /** このカラムの新着を通知してよいか。よければ、出したものとして覚える */
    fun admit(c: Column, count: Int, now: Long): Boolean {
        val toldByAnother = last.values.any {
            it.column.id != c.id && it.column.hasSameNews(c) &&
                if (c.site.countsOwnUnread) count <= it.count && now - it.at < UNREAD_SETTLES_IN_MS else now - it.at < (c.autoRefreshSecs ?: 0) * 1000L + 60_000
        }
        if (!toldByAnother) last[c.id] = Told(c, count, now)
        return !toldByAnother
    }
}

/** 自動更新と新着確認のタイマー。時計も WebView も読まない。決まりは `desktop/src-tauri/src/scheduler.rs` と同じ。時刻はミリ秒。`clears`：数えるのが、読むとサイトが 0 に戻す未読の数か（`countsOwnUnread` のサイト）。自動更新も通知もオフでも数える。`phase`：更新のズレ（間隔に対する千分率） */
class Scheduler(private val clears: Boolean = false, private val phase: Int = 0) {
    enum class Action { Refresh, CheckNewItems }

    /** 前に更新を試した時刻 */
    private var lastRefresh: Long? = null

    /** 次に更新する時刻と、それを決めたときの間隔（秒） */
    private var nextRefresh: Pair<Int, Long>? = null

    /** 前に、更新できる状態で呼ばれた時刻 */
    private var lastReady: Long? = null
    private var lastCheck: Long? = null
    private var postponed = false
    private var recount = false

    /** 前に数えた数。null なら、次に数えた数を基準にする。未読の数は 0 から始め、最初からある分も知らせる */
    private val base = if (clears) 0 else null
    private var count: Int? = base

    /** いま何をするか。`ready` でない間は時計を進めない。`catchUpMs`：止まっている間に番が過ぎたとき、動き出してからどれだけの中に散らすか */
    fun due(refreshSecs: Int?, notify: Boolean, ready: Boolean, now: Long, catchUpMs: Int = CATCH_UP_MS): Action? {
        if (refreshSecs == null && !notify && !clears) {
            lastRefresh = null; nextRefresh = null; lastReady = null; lastCheck = null; postponed = false; recount = false; count = base
            return null
        }
        if (!ready) return null
        val paused = lastReady?.let { now - it > PAUSED_MS } ?: false
        lastReady = now
        val checkedAt = lastCheck ?: now.also { lastCheck = it }
        val checkDue = recount || now - checkedAt >= CHECK_EVERY_MS
        // 見送りが続いている間は、確認と更新を交互にする。数えられないページでは確認の番が続くので、確認ばかりを先にすると更新が止まる
        val checkFirst = postponed && checkDue && lastRefresh?.let { checkedAt <= it } ?: false
        if (refreshSecs == null) {
            nextRefresh = null
            postponed = false
        } else if (refreshDue(refreshSecs, paused, now, catchUpMs) && !checkFirst) {
            lastRefresh = now
            nextRefresh = refreshSecs to now + refreshSecs * 1000L
            postponed = false
            return Action.Refresh
        }
        if (checkDue) {
            lastCheck = now
            return Action.CheckNewItems
        }
        return null
    }

    private fun refreshDue(secs: Int, paused: Boolean, now: Long, catchUpMs: Int): Boolean {
        // オンにして最初に見たときから、間隔＋ズレのあとに始める。選んだ間隔より早くは更新しない
        var next = nextRefresh?.takeIf { it.first == secs }?.second ?: (now + secs * 1000L + secs.toLong() * phase)
        // 止まっている間に番が過ぎたカラムは、一斉に更新せずに散らす
        if (paused && (postponed || next <= now)) {
            next = now + catchUpMs.toLong() * phase / 1000
            postponed = false
        }
        nextRefresh = secs to next
        return postponed || next <= now
    }

    /** 読んでいる途中や書きかけなので見送った。次の呼び出しでまた試す */
    fun postpone() { postponed = true }

    /** 更新したか、読み込み終えた。次の間隔を待たずに数え直す */
    fun refreshed() { recount = true }

    /**
     * 数えた結果を覚え、通知すべきなら true（前回より増えたときだけ）。
     * 未読の数が減って残っていれば、読んだあとに新しく増えた分
     */
    fun observe(new: Int, notify: Boolean): Boolean {
        val increased = count?.let { new > it || (clears && new in 1..<it) } ?: false
        count = new
        recount = false
        return notify && increased
    }

    companion object {
        const val CHECK_EVERY_MS = 10_000L

        /** 更新の番をこれだけ見ていなければ、止まっていたとみなす（ほかのセットを出していた、端末が眠っていたなど） */
        private const val PAUSED_MS = 30_000L
        private const val CATCH_UP_MS = 60_000

        /** 眠っている端末は 40 秒だけ起きる（`WakeReceiver`）。その間に、読み込んで数え終わるようにする */
        const val CATCH_UP_ASLEEP_MS = 20_000

        private val start = Random.nextInt(1000)
        private var count = 0

        /** カラムごとの更新のズレ。起動するたびに乱数で決めた所から、黄金比で進める。理由は `scheduler.rs` と同じ */
        fun nextPhase(): Int = (start + count++ % 1000 * 618) % 1000
    }
}
