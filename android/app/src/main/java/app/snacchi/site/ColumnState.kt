package app.snacchi.site

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** できたことの知らせを出しておく時間 */
const val NOTICE_MS = 3000L

/** カラムのヘッダーに出す知らせ。失敗は閉じるまで出す */
data class Notice(val message: String, val failed: Boolean = false)

data class Progress(val fileName: String, val received: Long, val total: Long?)

/** 画面が見る、1 カラムの実行中の状態。書くのは `ColumnHost` と保存の処理だけ。メインスレッドで触る */
class ColumnState {
    var url by mutableStateOf("")

    /** X のホーム上部のタブで出しているリスト。リストでなければ null。メニューを開いたときに調べる */
    var homeList by mutableStateOf<HomeList?>(null)
    var canGoBack by mutableStateOf(false)
    var canGoForward by mutableStateOf(false)
    var loading by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)

    /** 通信の失敗のあと、自動で読み込み直している */
    var reconnecting by mutableStateOf(false)
    var newItems by mutableIntStateOf(0)
    var notice by mutableStateOf<Notice?>(null)
    var progress by mutableStateOf<Progress?>(null)

    /** WebView を作り直すたびに増える。画面はこれを見て貼り直す */
    var generation by mutableIntStateOf(0)
}
