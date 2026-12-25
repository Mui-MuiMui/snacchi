package app.snacchi.site

import android.webkit.WebViewClient

/** 通信の失敗で読み込めなかったとき、いつ読み込み直すか。時計も WebView も読まない。時刻はミリ秒 */
class Reconnect {
    private var tries = 0
    private var gaveUpAt: Long? = null

    /** 何度か試してもだめだった */
    val gaveUp: Boolean get() = gaveUpAt != null

    /** 失敗した。次に試すまでの時間を返す。null なら、あきらめて利用者に知らせる */
    fun failed(now: Long): Long? {
        val wait = WAITS_MS.getOrNull(tries++)
        if (wait == null) gaveUpAt = now
        return wait
    }

    /** あきらめたあと、裏でもう一度試すころか。新着の確認が、一度の失敗で止まったままにならないように */
    fun due(now: Long): Boolean = gaveUpAt?.let { now - it >= REST_MS } ?: false

    /** 読み込めたか、はじめから試し直す */
    fun reset() {
        tries = 0
        gaveUpAt = null
    }

    companion object {
        /** 裏から戻った直後は、通信が使えるまで数秒かかることがある */
        val WAITS_MS = listOf(1_000L, 2_000L, 4_000L, 8_000L)
        const val REST_MS = 60_000L

        /** 待てば直ることがある失敗か。証明書の誤りや開けない URL は、試し直しても変わらない */
        fun canRecover(errorCode: Int): Boolean = when (errorCode) {
            WebViewClient.ERROR_HOST_LOOKUP, WebViewClient.ERROR_CONNECT, WebViewClient.ERROR_IO,
            WebViewClient.ERROR_TIMEOUT, WebViewClient.ERROR_UNKNOWN -> true
            else -> false
        }
    }
}
