package app.snacchi.site

import android.annotation.SuppressLint
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.MutableContextWrapper
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.Message
import android.os.SystemClock
import android.util.Log
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewGroup
import android.view.ViewStructure
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.net.toUri
import androidx.webkit.WebViewCompat
import app.snacchi.tr
import app.snacchi.workspace.Column
import app.snacchi.workspace.SiteId

/** `ColumnHost` が外に頼むこと */
interface HostEvents {
    /** いまの画面。裏で動いているだけなら null */
    fun screen(): Context?

    /** いま使っているカラムか */
    fun inUse(column: Column): Boolean

    /** 画面に出しているセットのカラムか */
    fun inCurrentSet(column: Column): Boolean
    fun urlChanged(column: Column, url: String)
    fun resolved(column: Column, result: Result<Resolved>)

    /** いいねした投稿のメディアを保存する */
    fun liked(column: Column, post: PostRef)
    fun newItems(column: Column, count: Int)

    /** 未読がないと分かった（`countsOwnUnread` のサイト）。数えられなかったときは呼ばない */
    fun allRead(column: Column)
    fun chooseFiles(params: WebChromeClient.FileChooserParams, done: ValueCallback<Array<Uri>>): Boolean
    fun fullscreen(view: View?, close: WebChromeClient.CustomViewCallback?)
    fun scrolled(column: Column, dy: Int)
    fun touched(column: Column)

    /** 横スワイプでカラムを動かせるか */
    fun canSwipe(): Boolean
    fun swiping(dx: Float)
    fun swiped(to: Int)
}

/** 1 カラムの WebView の持ち主。作成、休止、破棄、自動更新、新着の確認をする。メインスレッドで使う */
class ColumnHost(private val app: Context, column: Column, private val events: HostEvents) {
    var column = column
        private set
    val state = ColumnState().apply { url = column.url }
    var web: SiteWebView? = null
        private set
    private var context: MutableContextWrapper? = null

    /** WebView を作ったときの画面。パスワードの入力補助は、作ったときの画面とだけつながる */
    private var builtFor: Context? = null
    private var zoom: PageZoom? = null
    private val scheduler = Scheduler(clears = column.site.countsOwnUnread, phase = Scheduler.nextPhase())
    private var hiddenSince: Long? = SystemClock.elapsedRealtime()
    private var paused = false
    private val cover = ReloadCover { events.screen() as? Activity }
    private val main = Handler(Looper.getMainLooper())
    private val reconnect = Reconnect()
    private val retry = Runnable { web?.reload() }

    /** `search` で開いた検索のページか、そこから開いた投稿を見ている。検索を繰り返さないように、自動更新を止める */
    private var searched = false

    /** WebView がないまま検索したときの、その前のページ。履歴がないので、「戻る」で開けるように覚える */
    private var beforeSearch: String? = null

    /**
     * アプリが表にある間、見えていなくても動かし続けるか。通知するカラムは、別のセットを出していても続ける。
     * 自動更新だけのカラムは、別のセットを出している間は止める。誰も見ていないページのために通信しない
     */
    private val keepsRunning: Boolean get() = column.notifies || (column.pinned && events.inCurrentSet(column))

    fun update(column: Column) {
        this.column = column
        zoom?.set(column.zoomPercent)
        if (keepsRunning) open()
    }

    /** 見えているかどうか。見えたら、破棄していても開き直す */
    fun setVisible(visible: Boolean) {
        if (visible) {
            val back = hiddenSince != null
            hiddenSince = null
            open()
            resume()
            if (back && (state.reconnecting || reconnect.gaveUp)) reconnectNow()
        } else if (hiddenSince == null) {
            hiddenSince = SystemClock.elapsedRealtime()
        }
    }

    /** 選択肢やダイアログを出せるように、いまの Activity を渡す */
    fun attach(activity: Context?) {
        context?.baseContext = activity ?: app
    }

    fun open() {
        if (web == null) create()
    }

    fun navigate(url: String) {
        state.error = null
        stopReconnecting()
        web?.loadUrl(url) ?: create(url)
    }

    /** `url` は、このサイトの検索のページ */
    fun search(url: String) {
        if (web == null && (beforeSearch == null || !column.site.isSearchPage(state.url))) beforeSearch = state.url
        searched = true
        state.url = url // 移動が始まるまでの間に、検索から離れたと見間違えないように
        navigate(url)
    }

    /** 書きかけの文があるかをページに聞く。聞けなければ、ないものとして進む */
    fun checkDraft(done: (Boolean) -> Unit) {
        web?.evaluateJavascript(Adapter.HAS_DRAFT) { done(it == "true") } ?: done(false)
    }

    /** いま出しているリストを調べる。メニューを開いたときに呼ぶ */
    fun findHomeList() {
        state.homeList = null
        val w = web ?: return
        w.evaluateJavascript(Adapter.HOME_LIST) { if (w === web) state.homeList = Adapter.parseHomeList(it) }
    }

    /** ページを出している WebView の名乗り。アイコンの画像も同じ名乗りで取る。ページがなければ null */
    val userAgent: String? get() = web?.settings?.userAgentString

    /** ページが指定しているアイコンの URL を聞く */
    fun findIcons(done: (List<String>) -> Unit) {
        web?.evaluateJavascript(Adapter.ICONS) { done(Adapter.parseIcons(it)) } ?: done(emptyList())
    }

    fun reload() {
        state.error = null
        stopReconnecting()
        // 裏で作ったページなどは、いまの画面で作り直す（入力補助が効くように）
        if (web != null && builtFor !== events.screen()) destroy()
        web?.let(cover::reload) ?: open()
    }

    /** 画面が作り直された。動かし続けるカラムは、新着の記録が消えるので作り直さない */
    fun screenReplaced() {
        if (web != null && !column.pinned && builtFor !== events.screen()) destroy()
    }

    fun back() {
        val before = beforeSearch
        if (web?.canGoBack() != true && before != null) {
            beforeSearch = null
            navigate(before)
        } else web?.goBack()
    }

    fun forward() { web?.goForward() }

    /** いまの指の動きを、離すまでサイトに任せる。カラムの列の横スクロールにも取らせない */
    fun leaveTouchToSite() {
        if (vertical.touching) web?.leaveTouchToSite() // ページに届いていない指に使うと、次の操作まで効き続ける
    }

    private val vertical = VerticalMotion()

    /** 指の動きが縦に決まった。離すまでサイトに任せる */
    fun dragVertically() {
        if (vertical.dragged()) leaveTouchToSite()
    }

    /** 画面に最初の指が触れるところ。前の操作の指は残っていない */
    fun noFingers() = vertical.noFingers()

    /** 指で始めた縦スクロールが、慣性も含めて続いているか */
    val scrollsVertically: Boolean get() = web != null && vertical.isMoving(SystemClock.uptimeMillis())

    fun destroy() {
        val w = web ?: return
        web = null
        zoom = null
        cover.lift()
        stopReconnecting()
        (w.parent as? ViewGroup)?.removeView(w)
        w.destroy()
        state.generation++
        state.loading = false
        state.newItems = 0
    }

    /** 5 秒ごと。自動更新、新着の確認、休止と破棄 */
    fun tick(now: Long, foreground: Boolean, suspendAfterSecs: Int, discardAfterSecs: Int) {
        val hidden = hiddenSince?.let { (now - it) / 1000 } ?: 0
        if (column.notifies || (keepsRunning && foreground)) {
            open()
            resume()
        } else {
            if (!column.site.countsOwnUnread) state.newItems = 0
            if (hidden >= suspendAfterSecs) pause()
            if (web != null && hidden >= discardAfterSecs) discard()
        }
        val w = web ?: return
        if (hiddenSince != null && !paused && reconnect.due(now)) return reconnectNow()
        val ready = (keepsRunning || events.inCurrentSet(column)) && !state.loading && state.error == null && !state.reconnecting && !paused
        if (!state.loading && !column.site.isSearchPage(state.url) && !isPostPage(state.url)) searched = false
        val refreshSecs = column.autoRefreshSecs.takeUnless { searched }
        val away = column.notifies && hidden >= suspendAfterSecs
        // 投稿のページを最初に開くページに選んでいれば、戻る先の一覧がない
        val offFeed = isPostPage(state.url) || (searched && !column.site.countsOwnUnread)
        if (away && ready && offFeed && !isPostPage(column.homeUrl)) {
            backToFeed(w)
            return
        }
        val due = if (foreground) scheduler.due(refreshSecs, column.notifies, ready, now) else scheduler.due(refreshSecs, column.notifies, ready, now, Scheduler.CATCH_UP_ASLEEP_MS)
        when (due) {
            Scheduler.Action.Refresh -> refresh(w, away)
            Scheduler.Action.CheckNewItems -> checkNewItems()
            null -> Unit
        }
    }

    /** 長く見ていないので閉じる。書きかけの文があれば、休止したまま残す */
    private fun discard() {
        val w = web ?: return
        checkDraft { draft -> if (!draft && w === web && hiddenSince != null) destroy() }
    }

    /** 新着を数え直す。バッジが出ている間は 1 秒ごとに呼ばれ、触ったらすぐに消える */
    fun checkNewItems() {
        val w = web ?: return
        w.evaluateJavascript(Adapter.NEW_ITEMS) { raw ->
            val n = raw?.toIntOrNull()
            if (n == null || n < 0 || w !== web) return@evaluateJavascript
            val before = state.newItems
            state.newItems = n
            if (n != before) Log.i("snacchi", "${column.site.id} new=$before->$n")
            if (scheduler.observe(n, column.notifies)) events.newItems(column, n)
            if (n == 0 && column.site.countsOwnUnread) events.allRead(column)
        }
    }

    /** いいねした投稿を受け取る。保存がオンで、見えているカラムだけ。1 秒ごとに呼ばれる */
    fun takeLiked() {
        if (!column.saveLiked || column.site.saveLikedLabel == null || hiddenSince != null || paused || state.loading) return
        val w = web ?: return
        w.evaluateJavascript(Adapter.TAKE_LIKED) { raw ->
            if (w === web) Adapter.parseLiked(column.site, raw).forEach { events.liked(column, it) }
        }
    }

    /** アプリが裏に回ったとき。新着を通知しないカラムは止める */
    fun appHidden() {
        if (!column.notifies) pause()
    }

    /** 投稿や検索のページを開いたままだと新着を数えられないので、一覧に戻る。書きかけの文があれば戻らない。リンクから投稿を直接開いたときは、戻る履歴がない */
    private fun backToFeed(w: WebView) = checkDraft { draft ->
        if (draft || w !== web || hiddenSince == null) return@checkDraft
        if (w.canGoBack()) w.goBack() else w.loadUrl(column.homeUrl)
    }

    /** `away`：しばらく見ていない。読んでいる途中でも、書きかけの文がなければ読み込み直す */
    private fun refresh(w: WebView, away: Boolean) {
        w.evaluateJavascript(Adapter.REFRESH) { raw ->
            if (raw != "\"busy\"") Log.i("snacchi", "${column.site.id} refresh=$raw")
            if (w !== web) return@evaluateJavascript
            when (raw) {
                "\"done\"" -> scheduler.refreshed()
                "\"busy\"" -> if (!away) scheduler.postpone() else checkDraft { draft ->
                    if (draft || w !== web || hiddenSince == null) scheduler.postpone() else reloadToCount(w)
                }
                else -> reloadToCount(w)
            }
        }
    }

    private fun reloadToCount(w: WebView) {
        scheduler.refreshed()
        cover.reload(w)
    }

    /** はじめから試し直す */
    private fun reconnectNow() {
        stopReconnecting()
        state.error = null
        state.reconnecting = true
        retry.run()
    }

    /** 読み込めたか、もう試さなくてよい */
    private fun stopReconnecting() {
        main.removeCallbacks(retry)
        reconnect.reset()
        state.reconnecting = false
    }

    private fun pause() {
        if (!paused) web?.onPause()
        paused = true
    }

    private fun resume() {
        if (paused) web?.onResume()
        paused = false
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun create(url: String = column.url) {
        builtFor = events.screen()
        val ctx = MutableContextWrapper(builtFor ?: app).also { context = it }
        val w = SiteWebView(ctx)
        WebViewCompat.setProfile(w, column.profile) // 設定や読み込みより先に決める決まり
        w.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            setSupportMultipleWindows(true)
            javaScriptCanOpenWindowsAutomatically = false
            allowFileAccess = false
            allowContentAccess = false
        }
        // Service Worker の通信は、自分のサイトの Cookie でも「よそのサイト」として捨てられる。
        // Chiact はログインの照合に使う Cookie をそこで受け取るので、受け入れないとログインできない。ほかのサイトと、URL を指定したサイトも、同じ作りかもしれない
        if (column.site in setOf(SiteId.Chiact, SiteId.Mixi2, SiteId.Crepu, SiteId.MisskeyIo, SiteId.Web)) WebViewCompat.getProfile(w).cookieManager.setAcceptThirdPartyCookies(w, true)
        val adapter = app.assets.open("${column.site.id}.js").bufferedReader().use { it.readText() }
        val pages = if (column.site == SiteId.Web) "*" else "https://${column.site.postHost}"
        WebViewCompat.addDocumentStartJavaScript(w, adapter, setOf(pages))
        if (column.site == SiteId.X) WebViewCompat.addDocumentStartJavaScript(w, COLUMN_AS_SCREEN, setOf(pages))
        zoom = PageZoom(w, column.site.phoneWidth).also { it.set(column.zoomPercent) }
        w.webViewClient = Client()
        w.webChromeClient = Chrome()
        w.setOnLongClickListener { longPressed(w) }
        web = w
        paused = false
        state.generation++
        state.error = null
        w.loadUrl(url)
    }

    private fun longPressed(w: SiteWebView): Boolean {
        if (column.site == SiteId.Web) return false // 投稿は読めないので、OS の文字選択に任せる
        // 入力欄では、文字の選択と貼り付けのメニューを残す
        if (w.hitTestResult.type == WebView.HitTestResult.EDIT_TEXT_TYPE) return false
        val (x, y) = w.touchedCss()
        w.evaluateJavascript(Adapter.pressScript(x, y)) { raw ->
            events.resolved(column, runCatching { Adapter.parsePress(column.site, unquote(raw)) })
        }
        return true
    }

    private fun openOutside(url: String) {
        try {
            app.startActivity(Intent(Intent.ACTION_VIEW, url.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            state.notice = Notice(tr("開けるアプリがありません", "No app can open this"), failed = true)
        }
    }

    /** true なら、カラムの中では開かない */
    private fun divert(url: String, byUser: Boolean, newWindow: Boolean = false): Boolean = when (classify(column.site, web?.url, url, newWindow)) {
        LinkTarget.InColumn -> false
        LinkTarget.Block -> true
        LinkTarget.External -> byUser.also { if (it) openOutside(url) }
    }

    inner class SiteWebView(context: Context) : WebView(context) {
        private var touch = 0f to 0f
        private val swipe = SwipeTracker()
        private var velocity: VelocityTracker? = null
        private var gesture = 0
        private var originX = 0f

        fun touchedCss(): Pair<Float, Float> {
            @Suppress("DEPRECATION")
            val s = scale.takeIf { it > 0f } ?: 1f
            return touch.first / s to touch.second / s
        }

        fun leaveTouchToSite() {
            swipe.leaveToSite()
            parent?.requestDisallowInterceptTouchEvent(true)
        }

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(event: MotionEvent): Boolean {
            touch = event.x to event.y
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    vertical.touched()
                    events.touched(column)
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> vertical.released(SystemClock.uptimeMillis())
            }
            return trackSwipe(event) || super.onTouchEvent(event)
        }

        /** 横スワイプとして引き取ったら true。引き取ったときは、サイトには「取り消し」を渡す */
        @SuppressLint("ClickableViewAccessibility")
        private fun trackSwipe(event: MotionEvent): Boolean {
            val dp = resources.displayMetrics.density
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    originX = event.rawX - event.x
                    swipe.down(event.x / dp, event.y / dp, width / dp)
                    velocity?.recycle()
                    velocity = VelocityTracker.obtain()
                    val mine = ++gesture
                    val (x, y) = touchedCss()
                    if (events.canSwipe()) evaluateJavascript(Adapter.swipeFreeScript(x, y)) { if (mine == gesture) swipe.free = it == "true" }
                }
                MotionEvent.ACTION_POINTER_DOWN -> swipe.leaveToSite() // 拡大の操作
            }
            // 指に付いて画面が動くので、画面の上の位置で速さを測る
            velocity?.addMovement(MotionEvent.obtain(event).apply { setLocation(event.rawX, event.rawY) })
            when (event.actionMasked) {
                MotionEvent.ACTION_MOVE -> when (swipe.move(event.rawX / dp - originX / dp, event.y / dp)) {
                    SwipeTracker.Step.Site -> return false
                    SwipeTracker.Step.Claim -> {
                        val cancel = MotionEvent.obtain(event).apply { action = MotionEvent.ACTION_CANCEL }
                        super.onTouchEvent(cancel)
                        cancel.recycle()
                        return true
                    }
                    SwipeTracker.Step.Drag -> {
                        events.swiping(swipe.dx * dp)
                        return true
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    velocity?.computeCurrentVelocity(1000)
                    val v = if (event.actionMasked == MotionEvent.ACTION_UP) (velocity?.xVelocity ?: 0f) / dp else 0f
                    val to = swipe.up(width / dp, v) ?: return false
                    events.swiped(if (event.actionMasked == MotionEvent.ACTION_UP) to else 0)
                    return true
                }
            }
            return false
        }

        /**
         * パスワードの入力補助は、画面にあるページを全部読む。ほかのカラムのログイン欄や、別のサイトの ID が混ざらないように、
         * いま使っているカラムだけを見せる（`importantForAutofill` は、新しい Android では無視される）
         */
        override fun onProvideAutofillVirtualStructure(structure: ViewStructure, flags: Int) {
            if (events.inUse(column)) super.onProvideAutofillVirtualStructure(structure, flags)
        }

        /** 隠れたと知ったページは、タイマーを間引かれ、描画も新着の取得も止まる。通知するカラムは、見えていることにする */
        override fun onWindowVisibilityChanged(visibility: Int) =
            super.onWindowVisibilityChanged(if (column.notifies) View.VISIBLE else visibility)

        override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) {
            super.onSizeChanged(w, h, ow, oh)
            if (w != ow) zoom?.resized(w / resources.displayMetrics.density)
        }

        override fun onScrollChanged(l: Int, t: Int, oldl: Int, oldt: Int) {
            super.onScrollChanged(l, t, oldl, oldt)
            vertical.scrolled((t - oldt) / resources.displayMetrics.density, SystemClock.uptimeMillis())
            events.scrolled(column, if (t <= 0) Int.MIN_VALUE else t - oldt)
        }
    }

    private inner class Client : WebViewClient() {
        /** いまの読み込みが失敗したか。失敗したときも、WebView はエラーのページを「読み込み終えた」と知らせる */
        private var failed = false

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
            request.isForMainFrame && divert(request.url.toString(), request.hasGesture())

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
            state.loading = true
            state.error = null
            failed = false
            main.removeCallbacks(retry)
        }

        override fun onPageCommitVisible(view: WebView, url: String) {
            if (!failed) stopReconnecting()
        }

        override fun onPageFinished(view: WebView, url: String) {
            state.loading = false
            if (!failed) stopReconnecting()
            scheduler.refreshed() // 起動したときと手動の再読み込みのあとも、間隔を待たずに数える
        }

        /** 画面の中だけで URL が変わるサイトでも呼ばれる */
        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
            // ログイン画面に「戻る」で戻らないように、ログインを終えたら履歴を消す
            if (leftLogin(column.site, view.visited())) view.clearHistory()
            state.canGoBack = view.canGoBack() || beforeSearch != null
            state.canGoForward = view.canGoForward()
            state.url = url
            if (url.startsWith("https://") && classify(column.site, null, url) == LinkTarget.InColumn) events.urlChanged(column, url)
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (!request.isForMainFrame) return
            failed = true
            state.loading = false
            val wait = if (Reconnect.canRecover(error.errorCode)) reconnect.failed(SystemClock.elapsedRealtime()) else null
            Log.i("snacchi", "${column.site.id} load failed: ${error.description} (${error.errorCode}) retry=$wait")
            main.removeCallbacks(retry)
            state.reconnecting = wait != null
            if (wait != null) main.postDelayed(retry, wait) else state.error = error.description.toString()
        }

        /** ページのプロセスが落ちたとき。ここで片付けないと、アプリごと落ちる */
        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            destroy()
            if (hiddenSince == null || keepsRunning) state.error = tr("ページが停止しました", "The page stopped working")
            return true
        }
    }

    private inner class Chrome : WebChromeClient() {
        override fun onShowFileChooser(view: WebView, done: ValueCallback<Array<Uri>>, params: FileChooserParams) =
            events.chooseFiles(params, done)

        override fun onShowCustomView(view: View, callback: CustomViewCallback) = events.fullscreen(view, callback)

        override fun onHideCustomView() = events.fullscreen(null, null)

        /** 新しい窓で開くリンク。行き先だけを受け取って、同じカラムか既定のブラウザで開く */
        override fun onCreateWindow(view: WebView, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message): Boolean {
            if (!isUserGesture) return false
            val catcher = WebView(app)
            catcher.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(v: WebView, request: WebResourceRequest): Boolean {
                    val url = request.url.toString()
                    if (!divert(url, byUser = true, newWindow = true)) navigate(url)
                    main.post { v.destroy() } // 画面に貼っていない View の post は、いつまでも動かない
                    return true
                }
            }
            (resultMsg.obj as WebView.WebViewTransport).webView = catcher
            resultMsg.sendToTarget()
            return true
        }
    }
}

/** いまのページまでの履歴の URL */
private fun WebView.visited(): List<String> = copyBackForwardList().let { h -> (0..h.currentIndex).map { h.getItemAtIndex(it).url } }

/** `evaluateJavascript` が返す JSON の文字列リテラルを、中身の文字列に戻す */
fun unquote(raw: String?): String =
    runCatching { kotlinx.serialization.json.Json.decodeFromString<String?>(raw ?: "null") }.getOrNull() ?: ""
