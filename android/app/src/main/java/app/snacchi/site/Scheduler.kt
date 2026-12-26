package app.snacchi.site

import app.snacchi.workspace.Column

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

/** 自動更新と新着確認のタイマー。時計も WebView も読まない。決まりは `desktop/src-tauri/src/scheduler.rs` と同じ。時刻はミリ秒。`clears`：数えるのが、読むとサイトが 0 に戻す未読の数か（X、Bluesky、くるっぷ）。自動更新も通知もオフでも数える */
class Scheduler(private val clears: Boolean = false) {
    enum class Action { Refresh, CheckNewItems }

    private var lastRefresh: Long? = null
    private var lastCheck: Long? = null
    private var postponed = false
    private var recount = false

    /** 前に数えた数。null なら、次に数えた数を基準にする。未読の数は 0 から始め、最初からある分も知らせる */
    private val base = if (clears) 0 else null
    private var count: Int? = base

    /** いま何をするか。`ready` でない間は時計を進めない */
    fun due(refreshSecs: Int?, notify: Boolean, ready: Boolean, now: Long): Action? {
        if (refreshSecs == null && !notify && !clears) {
            lastRefresh = null; lastCheck = null; postponed = false; recount = false; count = base
            return null
        }
        if (!ready) return null
        val refreshedAt = if (refreshSecs == null) now.also { lastRefresh = null } else lastRefresh ?: now.also { lastRefresh = it }
        val checkedAt = lastCheck ?: now.also { lastCheck = it }
        val checkDue = recount || now - checkedAt >= CHECK_EVERY_MS
        // 見送りが続いている間は、確認と更新を交互にする。数えられないページでは確認の番が続くので、確認ばかりを先にすると更新が止まる
        val checkFirst = postponed && checkDue && checkedAt <= refreshedAt
        if (refreshSecs != null && (postponed || now - refreshedAt >= refreshSecs * 1000L) && !checkFirst) {
            lastRefresh = now
            postponed = false
            return Action.Refresh
        }
        if (checkDue) {
            lastCheck = now
            return Action.CheckNewItems
        }
        return null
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
    }
}
