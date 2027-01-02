# snacchi アーキテクチャ

> 2026-12-20 版。要件は [requirements.md](requirements.md)。ここに書いた型や関数の形は設計のスケッチで、試作で変わったら、誰が認めた変更かを添えてこの文書を直す。

## 1. 全体像

| 部分 | 言語 | 役割 |
|---|---|---|
| `adapters/` | TypeScript | サイトのページに注入するアダプタ。対応サイトごとのものと、URL を指定したカラム用（`web`）。両 OS で同じものを使う |
| `desktop/` | Rust（Tauri v2）＋ TypeScript（React） | Windows 版 |
| `android/` | Kotlin（Jetpack Compose） | Android 版 |

2 つの OS で共有するのは「アダプタ」と「アダプタとの約束（データの形）」と「テスト用の見本データ」だけ。アプリ本体は OS ごとに書く。

```
snacchi/
├─ docs/
├─ adapters/
│   ├─ src/protocol.ts        … アダプタとの約束（型）
│   ├─ src/x/  src/bluesky/  src/pommu/  src/chiact/  src/mixi2/  src/crepu/  src/misskey_io/  src/web/（src/misskey/ は Misskey のサーバーに共通の中身）
│   ├─ fixtures/              … 見本データ（Rust・Kotlin のテストでも読む）
│   └─ dist/                  … ビルド結果 x.js / bluesky.js / pommu.js / chiact.js / mixi2.js / crepu.js / misskey_io.js / web.js
├─ desktop/
│   ├─ src/                   … 枠の UI（React + Vite）
│   └─ src-tauri/             … Rust
├─ android/
├─ package.json
└─ pnpm-workspace.yaml
```

## 2. 設計で選んだこと

### 2.1 サイトのページとの通信：アプリから問い合わせる方式（pull）

| 案 | 内容 | 判断 |
|---|---|---|
| push | アダプタが投稿の情報を IPC でアプリへ送る | 不採用 |
| **pull** | アプリがアダプタの関数を呼び、結果の JSON を受け取る | **採用** |

- WebView2 の `ExecuteScript` も Android の `evaluateJavascript` も、JS の戻り値を受け取れる。両 OS で同じ形にできる
- サイトのページに IPC の入口を作らずに済む。push 方式だと、サイト側の JS（X のスクリプトなど）も同じ入口を呼べてしまう
- 右クリックや長押しはアプリ側で受けて、その座標をアダプタに渡す。投稿の上にボタンを注入する方式は、push が必要になるので採らない
- 制約：`ExecuteScript` は Promise を待たない。**アダプタの関数はすべて同期にする**。ネットワークが要る情報（X の動画の URL など）は、ページが読み込んだ API の応答をアダプタが横取りしてためておき、そこから返す
- **例外（Windows の横スクロールだけ）**：サイトの上の横のホイールは、その場でページが受け取り、アプリには届かない。アプリから聞きに行く形では間に合わないので、アダプタが `chrome.webview.postMessage` で動かす幅を送る（#66）。サイトのスクリプトも同じ入口を呼べるので、アプリは `{ type: "scroll_columns", dx: 数値 }` だけを受け付け、幅にも上限を付ける（`adapter_bridge::parse_scroll`）。悪用されてもカラムの列が横に動くだけで、ほかの操作には使えない

### 2.2 Windows のサイト用 WebView：webview2-com で直接作る

| 案 | 内容 | 判断 |
|---|---|---|
| Tauri の子 WebView | `Window::add_child`（`unstable`）で作り、足りない機能は `with_webview` で生の API を呼ぶ | 不採用 |
| **直接** | 枠の UI だけを Tauri の WebView にし、サイト用は webview2-com で自前で作る | **採用** |

- 必要な機能のほとんどが Tauri の外にある：プロファイル（作成時に指定する）、休止、右クリックメニュー、戻り値付きの `ExecuteScript`、Cookie の取得、メモリの目標値
- Tauri 経由で作ると、作成時にしか指定できないプロファイル名を渡せない可能性が高い
- サイト用の WebView2 は 1 つの環境（`CoreWebView2Environment`）を共有し、プロファイルで Cookie を分ける。要件の「環境を 1 つにまとめる」をそのまま満たす
- Windows 専用のコードになるが、デスクトップ版は Windows だけが対象なので問題ない
- 費用：WebView2 の COM を扱うコードを数百行書く
- 試作（§8）で、必要な API はすべて Tauri のウィンドウの中から使えることを確かめた

### 2.2.1 サイト用 WebView の置き方：コンテナ方式

> 2026-12-20：試作の結果を受けて追加。オーナーが承認。

| 案 | 内容 | 判断 |
|---|---|---|
| 直接 | 各 WebView を Tauri のウィンドウに直接置き、スクロールのたびに全部の位置を変える | 不採用 |
| **コンテナ方式** | Tauri のウィンドウの中に「見える範囲」の子ウィンドウを 1 枚置き、その中に全カラムを横に並べた「帯」の子ウィンドウを置く。WebView はすべて帯に載せ、スクロールでは帯だけを動かす | **採用** |

- 8 カラムの横スクロールで、1 回の位置合わせにかかる時間は、直接が中央値 6.3 ms（p95 10.1 ms）、コンテナ方式が中央値 1.25 ms（p95 2.8 ms）だった
- 直接だと、画面の端にかかったカラムの WebView が縮み、ページが組み直される。コンテナ方式では見える範囲で切り取るだけなので、組み直しが起きない
- 見た目のずれは、コンテナ方式で最大 1 フレーム分（11px 以下）
- **重なり順**：自前の WebView は、そのままだと Tauri（wry）の WebView の下に入って見えない。見える範囲の子ウィンドウを `HWND_TOP` で最前面に置く。wry の内部のウィンドウには触らない
- **入力先の復元**：ウィンドウを最小化から戻すと、wry が入力先を枠の UI に移してしまう。最後に入力先になったカラムを覚えておき、Tauri の `Focused(true)` で `MoveFocus` を呼んでそこへ戻す。枠の UI を押したときは覚えたものを捨てる（UI が `shell_clicked` を送る）ので、枠の UI で作業していたのにサイトへ入力先が飛ぶことはない
- **覆う範囲**：見える範囲の子ウィンドウは最前面にあるので、そのままだと WebView が載っていない場所（失敗・休止・破棄の表示を出しているカラム）でも下の枠の UI のクリックを奪う。ウィンドウ領域（`SetWindowRgn`）を、いま見えている WebView の矩形の和集合にして覆わない。`WM_NCHITTEST` で `HTTRANSPARENT` を返す方法は、枠の UI の WebView（別プロセス）まで届かず使えなかった。カラムのメニューを開いている間は、メニューの場所だけ領域から切り抜き、サイトを表示したまま下の枠の UI を見せる。ダイアログを開いている間は、見える範囲ごと隠す
- **移動の種類**：`NavigationStarting` の `IsUserInitiated` は、再読み込み、戻る・進む、こちらが呼んだ `Navigate` でも真になる。サイトの外へのリンクを既定のブラウザへ回す判断は、`NavigationKind` が新しい文書で、こちらが開いたものでもない移動だけに使う
- **リンクの振り分け（要件 F2-4）**：行き先は `policy::classify(site, 今いる URL, 行き先 URL)` で決める（純粋な関数）。サイトのホスト（`navigation_hosts`）と、サイトごとの「ログインの入口」（`login_entrances`。ホストとパスの先頭。Chiact は `accounts.clip-studio.com`、`accounts.google.com`、`x.com` の `/i/oauth2/`）への移動はカラムの中で開く。今いる URL がサイトのホストの外なら、ログインの途中とみなして、行き先がどこでもカラムの中で開く。サイトのホストに戻れば元の決まりに戻る。それ以外の外のリンクは既定のブラウザで開く（Chiact の投稿の中の x.com へのリンクはカラムで開かない）。今いる URL は `NavigationStarting` と `NewWindowRequested` の時点の `Source`。ポップアップで始まるログインは対象外（既定のブラウザへ回す）
- Tauri の同期コマンドはメインスレッドで動くので、WebView2 の COM オブジェクトをそのまま使える

### 2.3 状態の持ち主：Rust が持ち、枠の UI は表示するだけ

| 案 | 内容 | 判断 |
|---|---|---|
| UI が持つ | カラム構成や設定を TS 側で持ち、Rust は WebView の操作だけ | 不採用 |
| **Rust が持つ** | カラム構成・プロファイル・設定を Rust が持って保存する。UI は命令を送り、変更の通知を受けて描くだけ | **採用** |

- 右クリック、ダウンロード、休止、自動更新はどれも Rust 側で起きる。どれも「このカラムはどのサイトの、どのプロファイルか」を知る必要がある。UI が状態を持つと、Rust がいちいち問い合わせるか、写しを持つことになる
- 状態ごとの持ち主は次のとおり

| 状態 | 持ち主 | 寿命 |
|---|---|---|
| ワークスペース（カラム構成・プロファイル・設定） | Rust `workspace` | ファイルに保存 |
| カラムの実行状態（WebView、休止状態、URL、バッジ） | Rust `site_host` | アプリ起動中 |
| カラム本体の画面上の位置と大きさ | UI が測って Rust に知らせる | 毎回計算する（保存しない） |

- 拡大率はカラムの設定（`zoom_percent`）が持つ。Ctrl を押しながらの `ZoomFactorChanged` は利用者の操作として設定に覚え、それ以外（サイトを移ったときの戻りなど）は設定の値に直す。Windows 版は、100% 以外のときだけ、カラムのヘッダーの URL の右に今の値を出す（押すと 100% に戻る）

### 2.4 画面の重なり（Windows の制約）

サイト用の WebView は、枠の UI の WebView の上に乗る別のウィンドウになる。**枠の UI はサイトの WebView の上に何も描けない**（いわゆる airspace 問題）。そのためデザインには次の制約がある。

- トーストはカラムの上に重ねず、カラムのヘッダーかサイドバーに出す
- ダイアログ（カラムの追加、設定）を開いている間は、サイト用の WebView を隠す
- カラムのメニューは、サイトの WebView に穴を開けて見せる（§2.2.1）。影は穴の外に出るので見えない
- 右クリックメニューは WebView2 の標準メニュー（Chromium のもの）に snacchi の項目を足す。見た目は Chromium のまま
- カラムの横スクロールは、ヘッダー上のホイール、サイトの上の横のホイール（Shift＋ホイール、タッチパッドも）、下部のスクロールバー、サイドバーで操作する。サイトの上の縦のホイールはサイト内のスクロールに使う
- サイトの上の横のホイールを誰が使うかは、アダプタ（`adapters/src/common/wheel.ts`）が決める。横に送れる部品（X の複数画像など）の上と、画像やダイアログを開いている間はサイトのもの。端まで送ってあってもカラムは動かさない。それ以外はカラムを動かす。ひと続きの動きの途中では変えず、カラムが動いてポインタの下に来たほかのカラムにも `columnsMoving()` で知らせる
- 例外として、再読み込みの間だけ、前の画面の写しをサイトの上に重ねる（`site_host/cover.rs`）。サイトは読み込み直すと、文や画像を描くまで真っ白か仮の灰色の箱だけになるため。枠の UI ではなく、帯の中の子ウィンドウ（`WS_EX_LAYERED`）に描く。この種類の子ウィンドウには、マニフェストの `supportedOS` が要る（`windows-app-manifest.xml`）
  - 外すのは、新しいページにアダプタの `drawn()` が前の 7 割の中身を数えたとき、4 秒たったとき、カラムに触ったとき
  - 写しが 0.7 秒ほどで撮れなければ、重ねずに再読み込みする。最初に開くときやリンクで移るときは重ねない

Android は WebView も普通の View なので、この制約はない（長押しのボトムシートはサイトの上に重ねてよい）。

## 3. アダプタとの約束（`adapters/src/protocol.ts`）

```ts
export const PROTOCOL_VERSION = 1;

export type SiteId = "x" | "bluesky" | "pommu" | "chiact" | "mixi2" | "crepu" | "misskey_io" | "web";

export type MediaRef =
  | { kind: "image"; index: number; mediaId: string | null; url: string; ext: string; fallbackUrl?: string }
  | { kind: "video"; index: number; mediaId: string | null; url: string; ext: "mp4" };

export interface PostRef {
  site: SiteId;
  postId: string;
  account: string;   // アカウント名（ID）。表示名ではない
  url: string | null; // 正規化した投稿 URL（追跡用パラメータなし）。分からなければ null
  media: MediaRef[]; // 投稿内のすべてのメディア。元のサイズの URL
}

export type ResolveResult =
  | { ok: true; post: PostRef; hit: number | null } // hit: 座標の下にあったメディアの index
  | { ok: false; reason: "no_post" | "unsupported_page" | "data_missing" };

// アダプタが window.__snacchi に置くもの。すべて同期関数
export interface AdapterApi {
  protocol: typeof PROTOCOL_VERSION;
  site: SiteId;
  resolveAt(x: number, y: number): ResolveResult; // 座標は CSS ピクセル
  textAt(x: number, y: number): string | null;    // resolveAt が返す投稿の本文
  nameAt(x: number, y: number): string | null;    // その投稿の、投稿者の表示名。なければ null
  thumbAt(x: number, y: number): string | null;   // その投稿の、画面に出ている 1 枚目の画像か、動画の表紙の URL
  newItems(): number | null;                      // 未読の新着の数。まだ数えられなければ null
  hasDraft(): boolean;                            // 書きかけの文があるか
  swipeFree(x: number, y: number): boolean;       // その場所の横の動きを、サイトが使わないか
  columnsMoving(): void;                          // ほかのカラムの上で始まった横スクロールで、カラムが動いている（Windows）
  takeLiked?(): PostRef[];                        // 前に呼ばれてから、利用者がいいねを付けた投稿（§4.6）
  icons(): string[];                              // ページが指定しているアイコンの URL。先頭から順に試す
  drawn(): { page: number; amount: number };      // 画面に出ている文や画像の量。page は読み込み直すと変わる
  refresh(): "done" | "reload" | "busy";          // "reload" ならアプリが再読み込みする。"busy" なら見送り、次の定期処理でまた聞く
}
```

- カラムのサイトは決まっているので、アダプタはサイトごとに別ファイル（`dist/x.js` など）にし、そのサイトのものだけを注入する
- 注入はページの読み込み開始時（WebView2 の `AddScriptToExecuteOnDocumentCreated`、Android の `addDocumentStartJavaScript`）。API の応答を横取りするために必要
- **右クリックの取り返し**：サイトが右クリックを横取りして自前のメニューを出すと、WebView2 は `ContextMenuRequested` を出さない（X は画像の上でこれをする）。その場合、アダプタは `window` に capture 段階のリスナーを置き、`contextmenu` と右ボタンの押下・解放で `stopImmediatePropagation()` を呼ぶ。アダプタはサイトのスクリプトより先に動くので、サイトの処理より先に止められる。サイト独自の右クリックメニュー（X の「写真をポスト」など）は出なくなる。2026-12-20 に試作の X で確かめた
- アプリはアダプタを次の形で呼ぶ。アダプタがないときや約束のバージョンが違うときも、必ず JSON が返る

```js
(() => { const a = window.__snacchi;
  if (!a || a.protocol !== 1) return JSON.stringify({ ok: false, reason: "adapter_missing" });
  return JSON.stringify(a.resolveAt(X, Y)); })()
```

- アダプタは次の関数を任意で持てる（どちらも同期）。なければ UI は今までどおり URL から推測する
  - `account(): string | null`：ページにログインしているアカウント名（ID。`[A-Za-z0-9_-]` だけ）。`column_status` の `account` になる
  - `loggedIn(): boolean | null`：ログインしているか。`column_status` の `logged_in` になる。UI が「未ログイン」を出す根拠にする
  - `homeList(): { id: string | null } | null`：X のホーム上部のタブで出しているリストの番号。リストでなければ `null`、番号がまだ分からなければ `id` が `null`。`column_status` の `home_list`（リストのページの URL）になる
  - アプリは読み込みが終わったときと、5 秒ごとの定期処理（休止中は除く）、枠の UI を押したとき（メニューに前のタブのリストを出さないため）に聞く

### URL を指定したカラム（`web`）

対応サイト以外のページを開くカラム（#83）。`SiteId` に `web` を足し、カラムが最初の URL（`home`）を持つ。サイトごとの決まり（ホスト、投稿とメディアの URL）は空なので、保存やコピーの経路はどこかで間違えても検査で止まる。

- **アダプタ**（`adapters/src/web/`）：投稿は読まず、通信の応答も覗かない。するのは、書きかけと読み進めている途中の見分け、横スクロールと横スワイプの受け渡し、再読み込みの間の写しのための `drawn()` だけ
- **書きかけの見分け**（`typed.ts`）：`input` を受けた欄を覚え、文字が残っているかを見る。欄の作り（1 行の `input`、`contenteditable`、shadow DOM の中）を問わない。検索の欄は、送ったあとも文字が残るので、打っている間だけ数える。別のホストの枠（iframe）の中は読めないので、触った枠が出ている間は自動更新だけを見送る
- **上に開いたものの見分け**：画面を覆う `position: fixed` は、後ろに別の中身があるときだけ数える。ページ全体を固定して置く作りのサイトで、更新もスワイプも止まったままにならないように。更新では、ページに触る前から出ていたもの（サイトのお知らせなど）も数えない（`common/opened.ts` の `watchCover`。ほかのサイトも同じ）。`watchOpened` は、`popstate`（「戻る」「進む」）のあと 1 分も開いているとみなす。開いている間に見送った更新が、戻ったとたんに走らないように。URL を指定したカラムは使わない
- **見分けられないもの**：サイトが閉じて画面から消した投稿欄の中身と、一覧から投稿を開いているかどうか
- **`newItems()` は 0 を返す**：`null` は「まだ数えられない」なので、アプリが聞き続ける
- **リンク**：いまのページから移るものは、どこへでもカラムの中。新しいウィンドウで開くものは、いまと同じホスト（サブドメインも）ならカラムの中、違えば既定のブラウザ。ポップアップで始まるログインは、ほかのサイトと同じく対象外
- **安全**：追加できるのは `https` だけ。`javascript:`、`file:`、アプリ独自のスキームへは移らない。IPC は開けない（サイトから届くのは、ほかと同じ横スクロールの幅だけ）。いまのホストは、Windows では URL の行に、Android ではヘッダーにいつも出す（スクロールでツールバーを隠さない）
- **許可とダウンロード**：Windows は WebView2 の既定（カメラ・マイク・位置情報は、使う前に利用者に聞く。ダウンロードは OS のダウンロードのフォルダ）。Android は既定のまま、どれも断る
- **家の中の機器のアドレス**：止めない。`https` に限るので、入れて開けるものはわずか。ページの中からの通信は、ふつうのブラウザと同じ扱い
- URL の読み取りは `web_address.rs`（Android は `WebAddress.kt`）で、`adapters/fixtures/web-addresses.json` で突き合わせる
- `home` は `web` のカラムだけに書き出す。`web` を知らない 0.1.1 までの版は、`web` のカラムかプロファイルが残っていると設定を読めない（それより後の版の扱いは §4.2「新しい版が書いた設定」）

### X の広告投稿

- 広告には日時のリンクがなく、投稿の番号が画面のどこにも書かれていない。画像はカード（`card.wrapper`）の中にあり、リンクは広告主のサイトへ行く。そのため、画面に出ている投稿者・本文・画像を、受け取り済みの応答の投稿と突き合わせて決める（`x/store.ts` の `find`）。決めきれなければ `no_post`。新しい通信はせず、広告のリンクも開かない
- 画像や動画がカード（`unified_card`）の中にある投稿は、そこからも読む

### Bluesky

- 一覧と投稿のページは API（`/xrpc/app.bsky.*`）の応答から読む。API のホストはアカウントの置き場所ごとに違うので、パスだけで選ぶ
- **画像**：`url` は投稿されたファイル（`bsky.social` の `getBlob`）、`fallbackUrl` は表示用に作り直された同じ形式のもの（`cdn.bsky.app`）。作り直されたものは縦横が同じでも粗い（例：893 KB → 180 KB）。自分のデータを Bluesky の外に置いている人の分は `getBlob` が 400 を返すので、`fallbackUrl` を取る。動画には代わりがない
- **転送**：`getBlob` は、アカウントの置き場所（`*.host.bsky.network`）、その保管場所（`*.r2.cloudflarestorage.com`）へと転送する。ついていくのはこの 2 つだけで、Cookie と Referer は渡さない（`media_redirect_hosts`）
- **新着の数**：X と同じく、サイト自身が「通知」に付ける数字を使う（`adapters/src/common/bell.ts`、`counts_own_unread`）。ページが隠れていると数を取りに行かないのも X と同じ（§4.6）
- **投稿の中のリンク**：`go.bsky.app` の転送を通って外へ出る。サブドメインだが、既定のブラウザで開く（`outside_hosts`）
- アカウント名はドメインの形なので、`.` を許す。空の部分（`..` など）は通さない

### mixi2

- 通信の応答は読まない。投稿は、利用者が触れた場所の、画面に出ているものだけから読む。投稿の中のフォームにある `postId` と、投稿者のアイコンのリンクを使う
- ログインが要る一覧の作りは確かめていない。形が違って読めなければ「情報を取得できませんでした」と知らせる。書きかけ、読み進めている途中、上に開いたものの見分けは、`web` と同じものを使う（`common/unseen-site.ts`。くるっぷと共有）
- 新着は数えない
- 画像は 1 枚ずつだけ保存できる（`unavailable_saving`）。大きく開いたときと同じ、`l` の大きさを取る。WebP で届くので PNG にする。大きく開いた画像の上では、後ろの投稿の同じ画像から投稿を決める
- 動画は HLS（3 秒ずつの MPEG-TS）でしか配られない。アダプタはプレイリストの URL を渡し、アプリが断片をつないで mp4 に詰め替える。中身は作り直さない。Windows は自前（`media/hls.rs`、`media/remux.rs`。H.264 と AAC だけ）、Android は OS の `MediaExtractor` と `MediaMuxer`（`Hls.kt`）。プレイリストの読み方は `adapters/fixtures/hls-cases.json` で突き合わせる。暗号化されたものや、画質ごとに分かれたものは扱わない
- ログインは MIXI ID（`mixi.com` のサブドメイン）を通るものとして、ログインの入口に入れてある

### くるっぷ（`crepu`）

- 一覧と、投稿を開いた画面の作りは、利用者から届いた要素で確かめた
- **投稿の URL**：一覧の画面には投稿へのリンクも番号も書かれていない。一覧の 1 件を描くのに使われたデータ（React が要素に付けて持つ `__reactProps$…` の `item`）の `post_id` を使う。同じデータの `post_title` と `post_main_text` が画面の題名と本文に合わなければ、URL は `null` にして、コピーの項目を出さない。リポスト（`repost_id` が 0 でない）で比べる文がないときも同じ。投稿のページ（`/post/<数字>`）では、ページの URL を使う
- **画像**：サイトがブラウザからの画像の保存をできなくしているので、読まない。右クリックの取り返し（§3）で標準のメニューが戻るため、Windows では、そこからも画像の保存とコピーの項目を外す（`blocks_image_saving`）
- **新着の数**：X と同じく、サイト自身が「通知」に付ける数字を使う。ボタンは下のナビと左のメニューにあり、名前もリンクもないので、アイコンの形（`path` の頭）で見分ける。アイコンが変わると数えられなくなる
- 本文は `#main_text` の、画面に出ている分。題名があれば、その前に付ける

### Misskey（`misskey_io`）

- 中身は `adapters/src/misskey/` にあり、サーバーごとに違うもの（サイトの ID、ホスト、画像を配るホスト）だけを `src/misskey_io/index.ts` が渡す。**ほかのサーバーを足すとき**は、同じ形の `index.ts` と、ほかのサイトと同じ決まりごと（`site.rs`、`Model.kt`、`sites.json` など）を足す
- 本文とファイルは、ノートの入った応答（`install.ts` の `NOTES`。ログインや設定の応答は読まない）と、`/streaming` の WebSocket に届いた文から読む。一覧に流れてくる新しいノートのうち、ほかのサーバーのものは WebSocket にしか来ない。ノートのページの主役は、ページに書き込まれたデータ（`#misskey_clientCtx`）から読む。クラス名はビルドのたびに変わるので、アイコンのクラス（`ti-*`）と要素の並びで見分ける
- **画像と動画**：サイトが大きく開いたときと同じ `url`。ほかのサーバーから届いたものは `proxy.misskeyusercontent.jp` から配られる。この中継は、ブラウザー以外からの取得をもとのサーバーへ転送するので、保存には WebView の User-Agent をそのまま付ける（全サイト共通。`browser_headers`、`Saver.kt`）。動画は mp4 だけ
- 「センシティブ」で隠れているファイルは、画面に出るまで `media` に入れない（Misskey は、ログインしていないときや、本人が表示を断ったときに出さない）。隠れている分は `index` に数えないので、ファイル名の形式が `{n}` だけのときは、表示する前とあとで番号が変わる
- **いいね**：リアクションがその代わり。「＋」のアイコンが「－」に変わったら、付いたとみなす
- **新着の数**：サイトがベルのボタンに付ける数字
- **検索**：`/search?q=` は言葉が欄に入るだけ。ボタンは自動では押さない
- ホームのタブは端末ごとに 1 つだけ記憶されるので、同じログインのカラムを読み込み直すと、最後に選んだタブになる。リストとアンテナは URL がある
- ログインの画面は URL を変えずに出るので、ログインを終えたかは見分けない（Bluesky と同じ）

### アプリ側での検査（境界）

アダプタの JS はサイトのページの中で動くので、返ってきた値は信用しない。`adapter_bridge` で次を検査し、通らなければ「情報を取得できませんでした」と表示する。

- JSON を厳密に型へ変換する（知らない項目や型違いはエラー）
- 投稿 URL とメディア URL のホストが、そのサイトの許可リストにあること（例：X は `x.com`、`pbs.twimg.com`、`video.twimg.com`）
- `account`・`postId`・`mediaId` は `[A-Za-z0-9_-]` だけ。ファイル名に使うため（Bluesky の `account` は、`.` で区切った形も通す）

## 4. Windows 版（`desktop/src-tauri`）

### 4.1 モジュール

```
src/
├─ main.rs / lib.rs   … Tauri の起動、プラグインの登録、コマンドの登録、ウィンドウイベントの配線
├─ commands.rs        … 枠の UI との境界（Tauri コマンドとイベント）
├─ state.rs           … 起動中のワークスペースの持ち主。命令はすぐ保存、ページの移動で変わる URL は定期的にまとめて保存
├─ paths.rs           … データの置き場所（debug ビルドだけ環境変数 `SNACCHI_DATA_DIR` で移せる）
├─ workspace/         … ワークスペースの型、命令の適用、保存（純粋な処理。テストしやすい）
├─ site_host/         … サイト用 WebView2（メインスレッド専用）
│   ├─ env.rs         … 環境の作成、プロファイルの置き場所
│   ├─ container.rs   … 見える範囲と帯の子ウィンドウ（§2.2.1）、重なり順、覆う範囲
│   ├─ layout.rs      … UI が測った位置から置き場所を計算する（純粋）
│   ├─ view.rs        … 1 カラム分の WebView の作成・休止・破棄、イベントの受け取り
│   ├─ navigation.rs  … ページの移動と読み込みのイベント、開いている URL の記憶
│   ├─ polling.rs     … 書きかけの文・アカウント・新着をページに聞く。自動更新
│   ├─ zoom.rs        … カラムの拡大率の反映と記憶
│   ├─ profile.rs     … プロファイルのログイン情報の削除
│   ├─ keys.rs        … キーボード操作。キーの割り当て（純粋）と、WebView2 からの受け取り
│   ├─ policy.rs      … リンクの行き先の振り分け（純粋）
│   ├─ login_history.rs … ログインを終えたら履歴を消し、「戻る」でログイン画面に戻らないようにする（決まりは §6 の `LoginHistory` と同じ。履歴は DevTools の命令で読み、消す）
│   ├─ cover.rs       … 再読み込みの間、前の画面の写しを重ねておく（§2.4）
│   ├─ context_menu.rs … 右クリックでアダプタを呼び、メニューに項目を足す
│   ├─ menu.rs        … 足す項目の組み立て（純粋）
│   ├─ status.rs      … WebView2 のエラーを UI に見せる名前にする（純粋）
│   └─ adapters.rs    … `adapters/dist/<site>.js` を `include_str!` で埋め込む
├─ tray.rs            … タスクトレイのアイコンと、ウィンドウの出し入れ（§4.9）
├─ single_instance.rs … 二重に起動しない。2 つ目に渡された URL を受け取る（§4.9）
├─ launch.rs          … 起動のときに渡された URL（§4.9）
├─ autostart.rs       … PC の起動時に開く設定（§4.9）
├─ toast_identity.rs … 通知を出すアプリとしての Windows への登録（§4.10）
├─ registry.rs        … レジストリへの書き込み
├─ update/            … アプリの更新（§4.8）
│   ├─ release.rs     … リリースの読み方と版の比べ方（純粋）
│   ├─ fetch.rs       … GitHub からの取得と、SHA-256 の照合
│   └─ exe.rs         … exe の置き換えと、失敗したときの戻し方
├─ lifecycle.rs       … 休止と破棄の状態遷移（純粋な関数）
├─ adapter_bridge.rs  … アダプタの呼び出しと検査
├─ read_later.rs      … 「あとで見る」の一覧（§4.7）。`list.rs` は追加、削除、突き合わせ
├─ sync/              … スマホとの同期（§4.11）。`wire.rs` は暗号化と証明、`server.rs` は受ける側
├─ media/
│   ├─ filename.rs    … ファイル名の組み立て
│   └─ download.rs    … ダウンロード
└─ scheduler.rs       … 自動更新と新着確認のタイマー
```

WebView2 の COM オブジェクトは作ったスレッド（メインスレッド）でしか使えない。`site_host` はメインスレッドだけで動かし、ほかのモジュールは `AppHandle::run_on_main_thread` 経由で頼む。

### 4.2 ワークスペース

```rust
pub struct Workspace {
    pub columns: Vec<Column>,   // 並び順そのまま。すべてのセットのカラムが入る
    pub sets: Vec<ColumnSet>,   // 1 つ以上
    pub current_set: SetId,     // 画面に出しているセット
    pub profiles: Vec<Profile>,
    pub settings: Settings,
}

pub struct Column {
    pub id: ColumnId,
    pub site: SiteId,
    pub profile: ProfileId,
    pub url: String,            // 最後に開いていた URL。破棄後の復元にも使う
    pub home: Option<String>,   // 追加するときに指定した URL。`web` だけが持つ
    pub start_url: Option<String>, // 起動したときと「ホーム」で開くページ。選んだときだけ持つ
    pub icon: Option<String>,   // 利用者が選んだアイコン。小さな WebP の data URL
    pub icon_at: Option<u64>,   // アイコンを変えた時刻。同期で比べる（§4.13）
    pub width_px: u32,          // 240〜960。既定 380
    pub auto_refresh: Option<Duration>,
    pub notify: bool,
    pub set: SetId,             // どのセットのカラムか
}

pub struct ColumnSet { pub id: SetId, pub name: String }

pub struct Profile { pub id: ProfileId, pub name: String, pub site: SiteId }

pub struct Settings {
    pub save_root: PathBuf,
    pub filename_template: String,       // 既定 "{account}_{mediaId}"
    pub suspend_after: Duration,
    pub discard_after: Duration,
    pub theme: Theme,
    pub close_to_tray: bool,             // Windows 版だけ
    pub quiet_hours: QuietHours,         // 通知を止める時間帯
    pub language: Language,              // 画面の言語（System・Ja・En）
}

// 枠の UI からの命令。変更の手段はこれだけ
pub enum WorkspaceCommand {
    AddColumn { site: SiteId, profile: ProfileId },
    AddWebColumn { url: String, profile: ProfileId },   // URL を指定したカラム（§3）
    RemoveColumn { id: ColumnId },
    MoveColumn { id: ColumnId, to: usize },
    SetColumnWidth { id: ColumnId, width_px: u32 },   // 範囲外は 240〜960 に丸める
    SetAutoRefresh { id: ColumnId, every: Option<Duration> },
    SetNotify { id: ColumnId, on: bool },
    SetStartPage { id: ColumnId, url: Option<String> },   // `None` で指定をやめる
    SetColumnIcon { id: ColumnId, icon: Option<String> },   // `None` でサイトのマークに戻す
    MoveColumnToSet { id: ColumnId, set: SetId },
    CopyColumnToSet { id: ColumnId, set: SetId },
    AddSet { name: String, copy_current: bool },   // 足して切り替える
    RenameSet { id: SetId, name: String },
    MoveSet { id: SetId, to: usize },
    DeleteSet { id: SetId },             // 中のカラムも閉じる。最後の 1 つは消せない
    SwitchSet { id: SetId },
    CreateProfile { site: SiteId, name: String },
    SetSyncFeature { feature: SyncFeature, on: bool },         // 「あとで見る」とプロファイルの同期のオンとオフ（§4.13）
    SetProfileSync { profiles: Vec<ProfileName>, on: bool },   // プロファイルごとの同期のオンとオフ。「全部オン」ではまとめて渡す（§4.13）
    RenameProfile { id: ProfileId, name: String },
    DeleteProfile { id: ProfileId },     // 使っているカラムも閉じ、ログイン情報も消す
    UpdateSettings(Settings),
    Import { file: SettingsFile },       // 書き出したファイルのカラムと設定に入れ替える
}

impl Workspace {
    pub fn apply(&mut self, cmd: WorkspaceCommand) -> Result<Vec<Change>, WorkspaceError>;
}
```

- `apply` は純粋な処理で、`Change`（カラムの追加・削除など）を返す。`site_host` は `Change` を見て WebView を作ったり消したりする
- 保存は一時ファイルに書いてから置き換える。途中で落ちても壊れたファイルが残らない
- 幅は px の数値（下限 240・上限 960・既定 380。`design/tokens.json` の `size.column-width` と同じ値で、テストで突き合わせる）。古い保存ファイルの `"width": "narrow" | "normal" | "wide"` は、読み込み時に 300 / 380 / 480 px の `width_px` に直す
- 幅の変更と並べ替えのドラッグは、HTML5 のドラッグ＆ドロップではなくポインタイベントで作る（Tauri の Windows は `dragDropEnabled` が既定で有効で、HTML5 のドラッグが WebView に届かない）。つかんだ要素にポインタキャプチャを掛けるので、ポインタがサイト用 WebView（別の HWND）の上に出ても、離すまでイベントを受け続ける。幅のドラッグ中は UI 側の仮の幅で描き、サイト用 WebView の位置合わせは `report_layout` が毎フレーム送る。`apply` は離したときの 1 回だけ
- 実装では、時間は秒の整数（`*_secs: u32`）、パスは文字列で持つ（JSON と TypeScript に素直に写すため。#11 で決定）。型の持ち主は Rust で、TypeScript の型は ts-rs で `desktop/src/bindings/` に書き出す。休止と破棄までの既定は 5 分と 30 分

#### 最初に開くページ

`start_url` に持ち、起動したときに `url` をそこへ戻す（`return_to_start_pages`、Android は `atStartPages`）。動かしている間に休止や破棄から戻るときは、読んでいたページから続ける。

- **自動で覚えない理由**：最後のページ（`url`）は選ばなくても覚えているが、投稿や設定の画面を開いたまま閉じると、次もそこから始まる
- **`home` を使い回さない理由**：0.3.0 は、`web` でないカラムに `home` があると設定全体を読めない。新しい項目なら、知らない項目として残す
- **ホーム上部のタブ**（X のおすすめ、固定したリストなど）：切り替えても URL が変わらないので、タブそのものは覚えられない。X のリストは、代わりに専用のページ（`x.com/i/lists/…`）を覚える。ページ自身がリストを読み込んだ通信からアダプタの `homeList()` が番号を知り、メニューに「表示中のリストを最初に開く」を出す。選んでも今の画面は動かさず、次に起動したときから専用のページを開く。アプリから X へ余分な通信はしない。応答を待つ間にタブを変えたときなど、番号が確かでなければ覚えず、選べないことをメニューで知らせる。読み込むたびにタブを自動で押す方法は採らない。サイトから見て人の操作と違う動きになり、画面の作りが変わると壊れる
- URL の決まりは `adapters/fixtures/start-pages.json` で突き合わせる

#### カラムのアイコン

`icon` に、128 px の正方形の WebP を data URL で持つ。決まりは `icon.rs`（Android は `ColumnIcon.kt`）で、`adapters/fixtures/column-icons.json` で突き合わせる。

- **ファイルの場所を持たない理由**：元の画像を消したり、書き出した設定を別の端末で読んだりすると、出せなくなる。画像そのものを小さくして持てば、保存、書き出し、セットへのコピーがそのまま通る
- **ファビコン**：メニューで選んだときに 1 回だけ取る。アダプタの `icons()` が、読み込み済みのページから候補を答える。ページは読み込み直さず、自動でも取らない（X に余分な通信をしないため）。取りに行くのはアプリで、https だけ、2 MB まで、Cookie と Referer は付けない。候補はページが決めるので、画像でないものは飛ばして次を試す
- 小さくするのは、Windows では枠の UI（`iconImage.ts`。SVG と ICO も読める）、Android では OS のデコーダー（SVG は読めないので次の候補にする）
- 白い下地に載せて角丸で出す。背景が透明な黒い絵のファビコンが、暗い画面で見えなくなるため

#### カラムのセット

`columns` は 1 本のまま、カラムごとに `set` でセットを指す。セットごとに別の配列へ分けない。

- **0.3.0 に戻したとき**：0.3.0 は `sets`・`current_set`・`set` を知らない項目として残し、すべてのセットのカラムを並べて出す。分けて持つと、見えないカラムのプロファイルを 0.3.0 で消せたり、カラム ID が重なったりして、次に読めなくなる。0.3.0 のコードで開いて保存したファイルを `adapters/fixtures/column-sets.json` に置き、テストで読む
- **`set` のないカラム**：今のセットに入れる（0.3.0 で足したもの）。開いてすぐ見えるところに置く
- **セットを使っていないとき**（最初の「セット 1」（英語では「Set 1」）だけ）：保存ファイルと書き出すファイルに、セットのことを書かない
- **ほかのセットのカラム**：WebView を閉じず、画面の外のカラムと同じ休止と破棄に任せる（§4.4）。通知がオンなら動かし続け、自動更新だけなら止める。通知を止めると気づけず、誰も見ていないページの更新は通信の無駄になるため
- **同じカラムのコピー**：数えるのはどのカラムも続け、ほかのカラムが知らせたばかりの新着は通知しない（`scheduler::Announcements`）。1 つのカラムに任せる方式は、そのカラムがログインや通信でつまずくと、気づかないうちに通知が止まるので採らない
- **登録済みから選ぶ**：ほかのセットのカラムは `copy_column_to_set`、カラムのないプロファイルは `set` を付けた `add_column` で足す。どちらも同じプロファイルを使うので、ログインがそのまま使える。閉じた `web` のプロファイルは、開く URL が残っていないので出さない。選べるものの決まりは `columnView.ts` の `reusable` と `Model.kt` で同じにする
- **知らないサイトのカラム**：セットを消しても残す。知っている版が読むときに、そのときのセットに入る

#### 通知を止める時間帯

両 OS で同じ決まりにする（時間帯の判定は `adapters/fixtures/quiet-hours.json` で突き合わせる）。

- 時刻は 0:00 からの分で持ち、端末の時計で比べる。終わりの時刻は含まない。始まりのほうが遅ければ夜をまたぎ、同じなら 1 日中
- 止めるのは通知だけ。数えるのと、バッジは続ける。通知を出すところで、出す代わりにカラムを覚えておく（`held`）
- 時間帯が終わったら、覚えたカラムのうち、まだバッジが付いているものを 1 つの通知にまとめる。同じ新着を数えるカラム（コピーなど）は 1 つだけ出す。1 カラムだけなら、ふつうの通知と同じ形にする。すべて見ていれば何も出さない
- 時間帯が終わったときに端末が眠っていれば、次に起きたときに知らせる。設定を変えて止めるのをやめたときは、画面を見ているので知らせない
- 覚えたカラムは保存しない。止めている間にアプリを終了すると、まとめた通知は出ない（X などサイト自身の未読の数は、次に起動したときに知らせる）

#### 画面の言語

日本語と英語。初めは OS に合わせ（日本語でなければ英語）、設定で選べる。3 つの言語とも、文は `tr("日本語", "English")` と、使う場所に並べて書く（`lang.ts`、`lang.rs`、`Lang.kt`）。

- **文のファイルを分けない理由**：引数が足りなければコンパイルが通らないので、片方の抜けが起きない。`tr` に入れ忘れた文は `scripts/wording/pairs.mjs` が見つける。訳を直すときに、日本語と使う場所が一緒に見える
- **Android で文字列リソースを使わない理由**：アプリの中で選んだ言語を OS に渡す仕組みは Android 13 からで、12 では自前になる。自前で `LocalContext` を差し替える方法は、Compose のダイアログとシートの中では効かない。検査やエラーの文は、`Context` のない純粋なコードでも作る
- **OS の言語**：Windows は `GetUserDefaultUILanguage` で Rust が調べ、枠の UI は `get_os_lang` で聞く（二重に判定しない）
- **切り替え**：いまの言語はプロセスに 1 つ。枠の UI は `workspace_changed` で、Android は `Langs.now`（Compose の状態）で描き直す。トレイのメニューと、Android の常駐の通知は作り直す
- **セットを使っていないときの「セット 1」**：言語に合わせて「Set 1」になる。どちらの名前でも、使っていないものとして扱う
- **設定を読む前に出す文**：起動中の snacchi が応答しないときのメッセージだけは、設定ではなく OS の言語で出る
- **知らない言語**：新しい版が足した値は「OS に合わせる」として読む
- サイトのページの言語は変えない。アダプタも、アプリの言語を見ない

#### 新しい版が書いた設定

新しい版を使ったあとに古い版を起動しても、設定を失わないようにする。0.2.0 までの版は、知らないサイトや項目が 1 つでもあると設定全体を読めず、`workspace.json.broken` に移して空で始める。

- **知らないサイトのカラムとプロファイル**：`columns` と `profiles` には入れず、元の JSON と並びでの位置のまま `Workspace::kept` に持つ。画面には出さず、保存するときに元の位置へ書き戻す。見えないカラムがあれば、起動したときと読み込んだときに数を知らせる
- **知らない項目**：カラム、プロファイル、設定、全体のそれぞれが `unknown` に持ち、同じ場所に書き戻す
- **ID**：新しいカラムとプロファイルの番号は、`kept` のものとも重ねない。使った最大の番号は `profile_seq` と `column_seq` に持つ。`column_seq` は Windows だけが持ち、今ある番号から分かるときは書かない。0.3.0 は `column_seq` を使わないので、0.3.0 で足したカラムには、閉じた番号が付くことがある
- **ログイン情報**：Android が起動時に消す「一覧にないプロファイル」に、`kept` のものは入れない
- **値の形を変えるとき**：いまある項目の意味や型を変えたり、`theme` のような選択肢を増やしたりすると、古い版は今も全体を読めない。新しい項目を足す形で変える
- **設定を読めなかったとき**：空で始めるが、プロファイル ID は読めなかったファイルに見える番号の次から使う。Android は、`workspace.json.broken` がある間、一覧にないプロファイルのログイン情報を消さない。手で戻したときに、ログインが残っているようにするため

0.2.0 までの版に戻しても読めるように、あとから足した項目は、初期値のままなら書かない（`store::to_json`）。

どちらの OS も `adapters/fixtures/newer-workspace.json` で突き合わせる。

#### 設定の書き出しと読み込み

カラムと設定を 1 つの JSON（`snacchi-settings-<日付>.json`）に書き出し、Windows と Android のどちらでも読む。形は `transfer.rs` と `SettingsFile.kt` が持ち、`adapters/fixtures/settings-file/` で突き合わせる。

- `workspace.json` とは別の形にする。知らない項目は読み飛ばすので、項目を足しても前の版で読める。前の版が読むと困る変え方をしたときだけ `version` を上げる。大きい `version` は「新しい版のファイル」として断る
- **入れるもの**：プロファイルの名前とサイト、カラム（並び、`web` の最初の URL、最初に開くページ、アイコン、幅、拡大率、自動更新、通知）、ファイル名の規則、休止と破棄の時間、外観、通知を止める時間帯、言語
- **入れないもの**：ログイン情報と、最後に開いていたページの URL（ログインの途中の URL などが混ざりうるため）。読み込んだカラムは、最初に開くページか、最初の URL から開く
- **タスクトレイに残す設定**：`windows_close_to_tray` として Windows 版だけが書き、Windows 版だけが使う。PC の起動時に開く設定は、exe の場所と組なので書き出さない（§4.9）
- **保存先フォルダ**：`windows_save_root` として Windows 版だけが書き、Windows 版だけが使う。そのフォルダがない PC では、今の保存先のまま。Android の保存先は OS の許可と組なので、書き出さない
- **プロファイル**：サイトと名前が同じものは、この端末のものをそのまま使う（ログインも残る）。なければ作る。ファイルにないプロファイルも消さない
- **カラム**：すべて入れ替える。ID は新しく振り、閉じたカラムのものを使い回さない。カラムがあるときは、入れ替える前に確かめる
- **知らないサイト**：新しい版で書き出したファイルにあれば、`kept` に入れる。書き出すときは `kept` のものも含める。最初の URL は分からないので `url` を空にしておき、そのサイトを知る版が読むときに入れる
- 検査に 1 つでも通らなければ、何も変えない（幅と拡大率は範囲に丸め、使えないアイコンは外す）

### 4.3 枠の UI との境界（`commands.rs`）

| 方向 | 名前 | 内容 |
|---|---|---|
| UI → Rust | `get_workspace()` | 起動時に全体を取る |
| UI → Rust | `apply(cmd)` | `WorkspaceCommand` を送る |
| UI → Rust | `report_layout(rects, viewport, cutouts)` | 各カラム本体の位置と大きさと、メニューを見せるために切り抜く場所。ResizeObserver とスクロールのたびに送る |
| UI → Rust | `navigate(column, action)` | 戻る／進む／再読み込み／URL を開く |
| UI → Rust | `set_overlay(open)` | ダイアログの開閉。開いている間はサイト用 WebView を隠す |
| UI → Rust | `open_copied_url()` | コピーしてある URL を、そのサイトのカラムで開く。複数あれば `choose` を返し、UI が選んだカラムを `open_url(column, url)` に渡す。読み取りの決まりは `post_link.rs`（Android は `PostLink.kt`）で、`adapters/fixtures/post-links.json` で突き合わせる |
| UI → Rust | `parse_web_address(text)` | カラムの追加で入れた URL を読み取る（対応サイトの外、対応サイト、開けない） |
| UI → Rust | `get_read_later()`、`open_read_later(url)`、`remove_read_later(url)` | 「あとで見る」の一覧を取る、開く（`open_copied_url` と同じ流れ）、削除する |
| Rust → UI | `read_later` | 「あとで見る」の一覧が変わった |
| UI → Rust | `get_sync()`、`set_sync(on)`、`show_sync_qr(show)`、`remove_sync_device(id)` | スマホとの同期（§4.11、§4.13）の状態、オンとオフ、QR コードを出す、つないだスマホを消す |
| Rust → UI | `sync` | 同期の状態が変わった |
| UI → Rust | `search(columns, query)` | まとめて検索。選んだカラムで、サイトの検索のページ（`SiteId::search_url`）を 1 回ずつ開く。言葉の渡し方は `adapters/fixtures/searches.json` で Android 版と突き合わせる。開いたカラムは、検索から離れるまで自動更新を止める。WebView がなかったカラムには履歴がないので、前のページを覚えて「戻る」で開く |
| Rust → UI | `confirm_open` | 書きかけの文があるカラムで `action`（URL を開く、検索する）をしてよいかを確かめる。続けて届いたら、UI が 1 つずつ聞く |
| UI → Rust | `shell_clicked()` | 枠の UI が押された。最小化から戻したとき、サイトへ入力先を戻さないために使う |
| UI → Rust | `fetch_favicon(column, skip)` | 開いているページのファビコンを、元の大きさのまま data URL で返す。候補の `skip` 番目から探し、なければ `null`。UI が開けない画像なら、次の候補から頼み直す |
| UI → Rust | `pick_folder()` | 保存先フォルダを選ぶダイアログ（tauri-plugin-dialog）。選ばなければ `null` |
| UI → Rust | `export_settings()` | カラムと設定を、選んだ場所に書き出す。結果は `notice` で知らせる |
| UI → Rust | `pick_settings_file()` | 書き出したファイルを選んで読み、適用できるかまで調べて返す。まだ何も変えない。UI が確かめてから `Import` を送る |
| UI → Rust | `get_update()` | アプリの更新の状態（`UpdateState`）を取る |
| UI → Rust | `start_update(lose_drafts)` | 新しい版に入れ替えて起動し直す。書きかけの文があれば `draft` で止まる |
| UI → Rust | `postpone_update()` | 新しい版を知らせるダイアログの「あとで」。その版は、もうダイアログで知らせない |
| Rust → UI | `update` | `UpdateState` が変わった |
| Rust → UI | `workspace_changed` | ワークスペースが変わった |
| Rust → UI | `column_status` | URL、タイトル、戻れるか、読み込み中か、休止状態、新着数、アカウント名、ログイン中か、読み込みの失敗 |
| Rust → UI | `scroll_columns` | サイトの上の横スクロールで、カラムの列を動かす幅（px） |
| Rust → UI | `notice` | トーストに出す文（カラム ID 付き） |
| Rust → UI | `download_progress` | 動画などの進み具合 |

サイト用の WebView には Tauri の IPC を一切開けない（capabilities に remote を書かない）。サイト用の WebView は Tauri の WebView ではなく webview2-com で作るので、Tauri の初期化スクリプトも入らない。ホストオブジェクトも切ってある。ページから WebView2 へのメッセージは、横スクロールの幅だけを受け付ける（§2.1）。

- `column_status` の `lifecycle`：まだ 1 度も開いていないカラムは、見えていれば `live`（読み込み中）、見えていなければ `suspended`（見える位置に来たら開く）で知らせる。`discarded` は開いたあとに破棄したものだけ
- 読み込みに失敗している間（`load_error` が空でない間）は WebView を隠して、枠の UI の失敗の表示と再試行ボタンを見せる

### 4.4 休止と破棄（`lifecycle.rs`）

```rust
pub enum Lifecycle {
    Visible,
    Hidden { since: Instant },         // WebView はあるが見えていない。since は見えなくなった時刻
    Suspended { since: Instant },      // since は同じく見えなくなった時刻。破棄までの時間もここから数える
    Discarded,                         // WebView はない。URL は Column に残っている
}

pub enum LifecycleEvent { Shown, Hidden(Instant), Tick(Instant) }

pub enum Effect { Suspend, Resume, Destroy, Recreate }

// pinned: 通知がオンか、今のセットで自動更新がオンのカラム。Live のまま止めない
pub fn step(state: &Lifecycle, pinned: bool, ev: LifecycleEvent, cfg: &LifecycleConfig)
    -> (Lifecycle, Vec<Effect>);
```

状態を `Live { visible, hidden_since }` ではなく `Visible` と `Hidden { since }` に分けた（#2。見えていないのに時刻がない状態を作れなくするため）。見えているかどうかは、`report_layout` の位置と表示領域が重なるかで Rust が判断する。

- 休止は `IsVisible = false` にしてから `TrySuspend` を呼ぶ（WebView2 の決まり）。休止中は `ExecuteScript` が古い値をすぐ返すので、休止中のカラムにはアダプタを呼ばない
- メモリを大きく空けるのは破棄の方。試作では x.com（ログアウト状態）1 カラムがおよそ 100 MB で、8 カラムを全部休止しても 952 MB → 735 MB（23% 減）にしかならなかった。`MemoryUsageTargetLevel = Low` を足しても数 MB しか変わらない。そのため、破棄までの時間を設定の大事な項目として扱う
- 書きかけの文があるページは、休止はしても破棄しない。休止中は聞けないので、`tick` のたびに聞いておいた答えを使う（Android は破棄する前に聞く）
- プロファイルを分けても、増えるのはブラウザのプロセスの十数 MB だけで、プロセスの種類は増えない

### 4.4.1 キーボード操作（`keys.rs`）

- サイト用と枠の UI の両方の WebView で `AcceleratorKeyPressed` を受け、`shortcut` イベントで枠の UI に渡す。割り当ては Rust の 1 か所だけ。何をするかは `App.tsx` が決める
- WebView2 が知らせてくるのは Ctrl や Alt との組み合わせとファンクションキーだけ。サイトの 1 文字のショートカットと、文章の入力には触らない
- サイトから取り上げるのは Ctrl+1〜9、Ctrl+Tab、Ctrl+Shift+Tab、Ctrl+PageDown、Ctrl+PageUp、Ctrl+T、Ctrl+,。Ctrl+R（Ctrl+Shift+R）と F5 は、アプリの再読み込みに置き換える
- 変換中かどうかは、入力先のページに聞く（`TRACK_COMPOSING_SCRIPT`）。iframe の中の欄までは分からない
- 入力先を隠れた WebView に残すと、キーが届かなくなる。見えていないカラムへ移るときは、枠の UI に置いておき、見えたときに移す（`want_focus`）。入力先のカラムがあとから隠れるとき（読み込みの失敗、横スクロール、ダイアログ）も同じ
- 選択中のカラムはセットごとに枠の UI が覚える。サイトに入力先が移ったら `column_focused` で知らせる

### 4.4.2 自動更新のズレ（`scheduler.rs`、`Scheduler.kt`）

- **始まり**：オンにしたときか起動して読み込んだあと、「間隔＋ズレ」（ズレは 0 から間隔まで）で最初の更新をする。そのあとは、選んだ間隔のまま。選んだ間隔より早く更新することはない
- **ズレの決め方**：起動するたびに乱数で決めた所から、カラムを作った順に黄金比（0.618）で進める。1 つずつ乱数にすると、たまたま重なったカラムが、間隔が同じなのでずっと重なり続ける
- **止まっていたあと**：30 秒より長く番を見ていなければ（ほかのセットを出していた、PC が眠っていた、アプリが裏にいた）、番が過ぎていたカラムを、そこから 60 秒の中に散らす。Android が裏にいるときは、起きているのが 40 秒だけなので 20 秒の中にする
- 更新の回数に上限は付けない
- **X のホーム上部のタブでリストを出している間**：読み込み直すとタブの選択が消えるので、しばらく見ていなくても再読み込みしない。X の「新しいポストを表示」が出ていれば押し、なければ何もせずに `done` を返す（`busy` だと、しばらく見ていないカラムをアプリが読み込み直す）。通知の数は X が自分で更新するので、再読み込みがなくても数えられる

### 4.4.3 プロセスが終わったときの復旧（`recovery.rs`）

- ページの描画プロセスが終わったら、そのカラムの WebView を作り直す。ブラウザのプロセスが終わったら、環境とプロファイルの操作口を捨て、全カラムを片付ける。GPU などの補助のプロセスは、WebView2 に任せる
- `ProcessFailed` のイベントの中では WebView を閉じず、イベントが終わってから片付ける。ブラウザのプロセスの終わりは全カラムに届くが、最初の 1 つで全部を片付けるので、残りは世代が合わずに捨てられる
- 自動で作り直すのは、見えているカラムと動かし続けるカラムだけ。2 秒待ってから、10 分に 2 回まで。超えたら「読み込めませんでした」と再試行ボタンを出す。ほかのカラムは、次に見えたときに作り直す

### 4.5 投稿への操作の流れ（右クリック）

1. WebView2 の `ContextMenuRequested` で座標を受け取る。メニューの表示を待たせるため、イベントの延期（deferral）を取る
2. `adapter_bridge` が `resolveAt(x, y)` を呼んで検査する。座標は `Location`（DIP）を `ZoomFactor` で割って CSS ピクセルにする。表示倍率（rasterization scale）では割らない。割ると倍率 150% で数十 px ずれる
3. 成功したら、標準メニューの先頭に「URL をコピー」「あとで見る」「この画像を保存」「すべての画像を保存」「動画を保存」のうち使えるものを足す
4. 選ばれたら、コピーはクリップボード、「あとで見る」は `ReadLater`、保存は `media::download` へ

### 4.6 保存（`media/`）

```rust
/// `/` 区切りの相対パスを返す。規則の `/` がフォルダの区切り（変数の値の区切り文字は `_` にする）
pub fn render_filename(template: &str, vars: &FilenameVars) -> Result<String, TemplateError>;

pub struct DownloadJob {
    pub url: Url,
    pub dest: PathBuf,              // save_root の下。フォルダは規則の `/` で決まる
    pub webp_to_png: bool,          // 取得した WebP を PNG にして置く
    // AVIF は、取得のあとにカラムのページへ頼んで PNG にする（下の説明）
    pub cookies: Option<String>,    // そのカラムのプロファイルの Cookie
    pub referer: Option<String>,
}

pub enum DownloadOutcome { Saved(PathBuf), AlreadyExists(PathBuf) }
```

- 保存先は `save_root` + 規則の出力。既定の規則ではサイトごとのフォルダを作らない。`plan()` は各部分が通常の名前であること（`..`・ドライブ名・区切りを含まない）と、`save_root` の下に収まることを確かめる。`validate_template` は仮の値で組み立てて、空の部分・`.`・`..`・先頭の `/` を設定の保存前に弾く
- Pommu の画像は WebP（非可逆）でしか取れない。`ext` が `webp` の画像は、`.part` に取得したあと `image` crate（`webp`・`png` 機能だけ、純 Rust）で PNG に書き直し、拡張子を `png` にする。同名の判定も変換後の名前。変換に失敗したら `.part` を消してエラーにする
- Chiact の投稿者の ID は画面に出ないので、ページが受け取ったデータ（一覧の API の応答、投稿ページの埋め込み）から読む。分からないときは `chiact` にする。元のサイズの画像の URL は投稿ページのデータにだけあり、一覧から保存すると幅 960 px の縮小版になる
- Chiact の画像は AVIF でしか取れない。AVIF を読む Rust の部品は C のライブラリが要るので、取得した中身をカラムのページに渡し、`createImageBitmap` と `OffscreenCanvas` で PNG にさせる（`site_host::run_in_page`）
- 新着の数：Pommu と Chiact は、一覧の投稿の新しさ（Pommu は日時、Chiact は番号）を、`sessionStorage` に置いた「どこまで見たか」と比べる（`adapters/src/common/unread.ts`）。X、Bluesky、くるっぷ、Misskey は、サイトの「通知」のリンクに付く数字をそのまま使い、利用者が X の通知を開いたら、数字が残っていても 0 とみなす（`adapters/src/common/bell.ts`。合計だけで、いいねやフォローも含む。一覧の新しい投稿は、更新のたびに並びが変わって当てにならないので数えない）。X と Bluesky は、ページが隠れていると数を取りに行かず、隠れたまま読み込み直しても数字が付かないので、アダプタが「見えている」と伝える（`adapters/src/common/look-visible.ts`）。取りに行く間隔はサイトが決め、画面に出しているときと変わらない。くるっぷは確かめていない。自動更新も通知もオフでも読み、ページを読み込み終えたら（起動したとき、手動の再読み込みを含む）すぐに読む。起動したときにすでに付いている数も知らせる。Android は、サイトで読まれて数字が 0 になったら、出してある通知を消す（読み込み中やログアウト中など、数えられないときは消さない）。Windows は、通知のライブラリに消す手段がないので残る。再読み込みのあとは、数えられるまで定期処理のたびに聞き直す。バッジが出ている間は 1 秒ごとに聞き、カラムに触ったらすぐに消す
- Pommu の画像は、そのカラムの WebView に取らせる（`site_host/page_fetch.rs`。DevTools の `Runtime.evaluate` でページの `fetch` を呼び、base64 で受け取る）。Pommu の CDN は、ブラウザ以外からの取得を 403 で断るため（2026-12-22 に確認）。User-Agent を偽ってブラウザのふりをすることはしない
- 保存の失敗は、カラムのヘッダーに閉じるまで出す（`Notice::failed`）。ほかの知らせは 3 秒で消す
- 同じ名前のファイルがあれば保存しない（要件 F5-6）
- **いいねした投稿の保存**（要件 F5-11）：カラムの `save_liked`。オンのときだけ保存ファイルに書く
  - アダプタ（`adapters/src/common/likes.ts` と、サイトごとの `likes.ts`）が、利用者のクリック（`isTrusted`）をサイトより先に見る。押す前にいいねが付いていなければ、その投稿を覚える。サイトの画面がいいね済みに変わったら、`takeLiked()` で渡す。通信はしない
  - アプリは、オンで見えているカラムに 1 秒ごとに `takeLiked()` を聞く。10 秒聞かれなければ、アダプタは見張るのをやめる。サイトからアプリへ送る入口は増やさない（§2.1）
  - いいね済みの見分け方：X は `data-testid` が `unlike`、Bluesky は塗りつぶしのハート、Pommu は `like-icon-active`、Chiact はリアクションの `aria-pressed`
  - 返ってきた投稿は、右クリックのときと同じ検査を通す。1 度に受け取るのは 20 件まで
  - 保存は 1 件ずつ。X では、ファイルごとに 3 秒あける（`liked_save_interval`）。保存済みのものは取りに行かないので、待たない
- `.part` に書いてから名前を変える。途中で失敗しても半端なファイルが本名で残らない。やり直しても結果は同じ
- Pommu・Chiact の画像がログイン前提なら、そのプロファイルの Cookie を WebView2 の CookieManager から取って付ける

### 4.7 データの保存先

snacchi が持つデータは「設定」と「ログイン状態」の 2 種類。持ち主も置き場所も別にする。

| データ | 中身 | 持ち主 | Windows の置き場所 | Android の置き場所 |
|---|---|---|---|---|
| 設定 | カラム構成、プロファイルの一覧（名前とサイト）、保存先フォルダ、ファイル名の規則、休止・破棄までの時間、外観 | snacchi（`workspace`） | `%APPDATA%\<識別子>\workspace.json` | アプリ専用の領域の `workspace.json` |
| ログイン状態 | 各サイトの Cookie、localStorage など | WebView（サイトが書く） | `%LOCALAPPDATA%\<識別子>\sites\EBWebView\WV2Profile_<プロファイル ID>`（枠の UI の WebView2 のデータとは別のフォルダにする。環境の設定が違うと同じフォルダは使えない） | アプリ専用の領域の WebView のデータ（プロファイルごと） |

`<識別子>` は Tauri の `identifier`（未定）。

- **パスワードは snacchi が持たない**。ログインはサイト自身のログイン画面で行い、サイトが Cookie を書く。snacchi が知るのは「プロファイルの名前」と「どのサイトか」だけ
- WebView のパスワード自動保存（`IsPasswordAutosaveEnabled`）は使わない（既定のオフのまま）。Cookie が残るので、ログインし直す機会は少ない
- ログイン状態は Chromium の仕組みで暗号化して保存され、Windows のユーザーアカウントに結び付く（DPAPI）。別のユーザーや、ファイルを持ち出しただけの人には読めない。同じユーザーで動く悪意のあるソフトは防げない（ふつうのブラウザと同じ）
- プロファイルを削除すると、そのプロファイルのフォルダを消す。そのアカウントはログアウトした状態になる（設定画面に明示する）
- 設定ファイルは一時ファイルに書いてから置き換える（§4.2）
- 更新を後回しにした版は、設定とは別の `update-later.txt`（`x.y.z` だけ。Windows は `workspace.json` の隣、Android はアプリ専用の領域）に置く。0.2.0 までの版は、`workspace.json` に知らない項目があると設定を読めない
- 「あとで見る」の一覧は `read-later.json`（Windows は `workspace.json` の隣、Android はアプリ専用の領域）に置く。古い版が設定を読めなくなるのを避けるためと、設定の書き出しに入れないため。項目はファイルの中身のまま持ち、この版で読めないサイトのものと知らない項目も書き戻す（`read_later.rs`、`ReadLater.kt`。`adapters/fixtures/read-later.json` で突き合わせる）。読めないファイルは `.broken` へ移す
- 「あとで見る」の小さな画像は `read-later-thumbs/` に、投稿の URL の SHA-256 から決まる名前の JPEG（240 × 240）で置く。追加したときに 1 回だけ、保存（§4.6）と同じ取り方で、画面に出ている画像（`thumbAt`）を取る。取れなければ画像なしで出す。Windows の枠の UI は `http://later.localhost/<ファイル名>`（Tauri の独自スキーム。サイト用の WebView からは使えない）で読む
- 設定はほかの端末と同期しない。ほかの端末へは、書き出したファイルで移す（§4.2）。ログイン状態は移せない（暗号化がその PC に結び付くため）

### 4.8 アプリの更新（`update/`）

GitHub のリリースから新しい版を取ってくる。リリースの決まりは [release.md](release.md)。両 OS で同じ流れにする（Android だけの話は §6.1）。

1. 起動時に `releases/latest` を 1 回見る。新しい版があれば、「更新する」「あとで」のダイアログで知らせ、設定のいちばん上に「アプリを x.y.z に更新」を出して、設定のボタンに点を付ける。「あとで」を選んだ版は、起動し直してもダイアログを出さない。Esc や外側を押して閉じただけなら、うっかりかもしれないので、次に確かめたときにまた出す。どちらでも項目と点は残る。確かめられなかったときは何も出さない。設定の「更新を確認」（`check_now`、Android は `checkNow`）は、押すとすぐに 1 回見て、最新だったか、確かめられなかった理由をボタンの横に出す。見つけたら、ボタンが更新の項目に替わる（ダイアログは出さない）。自動で確かめる間隔には影響しない
2. 「更新する」かその項目を押すと、裏でダウンロードする。その間もふつうに使え、サイドバー（Android のスマホの幅ではツールバー）に進み具合を出す
3. 途中の保存が終わるのを待ち、書きかけの文があるかを全カラムに聞く。あれば、続けてよいかを利用者に確かめる
4. exe を置き換えて、起動し直す

Windows の置き換えは Capturecard_Viewer と同じ方式。新しい exe を `<exe>.new` に用意し、動いている exe を `<exe>.old` へ、`.new` を元の名前へ改名する。途中で失敗したら元に戻す。新しい exe は、設定を保存して終わる最後に起動する。`.old` は、新しい版が 60 秒動いてから消す（すぐ落ちたときに、手で名前を戻せるように）。

**何が守られるか**

| 起こりうること | 守り |
|---|---|
| 通信の途中でのすり替え | `https` だけを使う（移動先も）。取りに行く場所は、このリポジトリのリリースの URL をアプリが組み立てる。応答に書かれた URL は使わない |
| ダウンロードの破損、ファイルの取り違え | `SHA256SUMS.txt` と合わなければ捨てる |
| 古い版への巻き戻し | いまより新しい `x.y.z` だけを受け付ける |
| **リポジトリや GitHub のアカウントの乗っ取り** | **Windows では守れない。** `SHA256SUMS.txt` も同じリリースにあるので、両方を差し替えられると見分けられない。防ぐには exe への署名が要る。Android は、署名鍵が別に守られていれば、OS が違う署名の APK を断る |

### 4.9 起動と終了（`tray.rs`、`single_instance.rs`、`autostart.rs`）

- **タスクトレイに残す**：設定がオンなら、ウィンドウを閉じても隠すだけにする。隠している間は、どのセットも出していないものとして扱う（§4.2 の「ほかのセットのカラム」と同じ）。通知がオンのカラムだけが動き続け、ほかは休止と破棄に任せる。Pommu と Chiact は一覧を更新しないと数えられないので、「休止するまで」の時間が過ぎたら、読んでいる途中でも読み込み直し、投稿を開いていれば一覧に戻る（Android と同じ。書きかけの文がある間はしない）。アイコンを出せないときは、戻す手段がなくなるので、ふつうに終わる
- **新着の点**：どれかのカラムにバッジが付いていれば、アイコンに点を付ける。1 秒ごとに見る
- **二重に起動しない**：同じデータを使うものは 1 つだけ動かす。名前付きのイベントがあれば動いているとみなし、画面に出ないウィンドウへ `WM_COPYDATA` で URL を渡して終わる。受け取ったほうがウィンドウを開く。相手が起動の途中や終わりかけなら 30 秒まで待ち、その間に終わったら自分が 1 つ目になる。待っても受け取らなければ、開けなかったことを知らせる。更新で起動し直すときは、新しい exe を起動する前にイベントを手放す
- **URL を渡して開く**（`snacchi.exe <URL>`）：流れは「コピーした URL を開く」と同じ。引数は外から来る値なので、全体が http(s) の URL で、対応サイトのものだけを使い、ほかはファイルのパスなどとして扱わずに断る。いくつかあれば最後の URL を使う（BrowseRouter などの振り分けるツールは、URL を最後に付ける）。枠の UI が聞き始めるまで `launch::Pending` に並べておき、1 つずつ開く。更新で起動し直すときは、引数を引き継がない
- **カラムの指定**（`--column c2`）：利用者がほかのツールに書いておくので、書き方と ID の決まりは変えない。ID は `ColumnId` をそのまま使い、設定の「カラムのセット」で見てコピーできる。並べ替えとセットの移動では変わらず、作り直し、コピー、設定の読み込みでは新しくなる。閉じて空いた番号は使い回さない（`column_seq`）。使い回すと、古い指定のまま別のアカウントで開いてしまう。カラムがない、別のサイト、ID の形でないときは、カラムが 1 つでも選んでもらい、選ぶ画面に理由と、選べるカラムの ID を出す。画面の下の知らせは、3 秒で消えるうえに選ぶ画面の後ろになるので使わない
- **開くのが繰り返しにならないように**：渡された URL は、必ずカラムの中で開き、既定のブラウザへは回さない。対応していない URL も、既定のブラウザへ回さずに断る。カラムから既定のブラウザへ回るのは、利用者がリンクを押したときだけ（§2.2.1）。振り分けるツールが snacchi に戻しても、1 回で止まる
- **PC の起動時に開く**：`HKCU\...\CurrentVersion\Run` の `snacchi` に exe の場所を書く。持ち主はレジストリで、`workspace.json` には持たない（タスクマネージャーでも変えられ、二重に持つと食い違うため）。起動するたびに、今の exe の場所に書き直す。exe を移動したら、次に手で起動したときに直る。更新は同じ名前で置き換えるので、そのまま使える。オフにすると、タスクマネージャーが書いた `StartupApproved\Run` の値も消す
- debug ビルドは、レジストリの名前を `snacchi (debug)` にして、普段使うほうの設定に触らない

### 4.10 Windows の通知（`toast_identity.rs`、`site_host/notify.rs`）

- **登録**：Windows は、登録のない ID（AppUserModelID）の通知を捨てる。エラーは返さず、イベントログにも「配信」と残るので、アプリからは分からない。インストーラーがないので、起動するたびに自分で登録する
- **登録するもの**：`HKCU\Software\Classes\AppUserModelId\app.snacchi` に、表示名（`DisplayName`）とアイコンの場所（`IconUri`）を書く。アイコンは `%LOCALAPPDATA%\app.snacchi\notification-icon.png` に置く。exe を消しても残る。パスの区切りが `/` だとアイコンが出ず、Windows は ID ごとに、はじめのアイコンを覚えていることがある
- **スタートメニューのショートカットは使わない**：それでも登録できるが、exe を移動するとリンクが切れる
- **debug ビルド**：普段使うほうの登録に触らないよう、登録しない。`target\debug` で動かすと、プラグインが PowerShell の名前で通知を出す。登録を試すときは、`tauri build --debug --config` で `identifier` を変え、exe を `target` の外に置く
- **確かめ方**：通知を出す処理が呼ばれた記録では足りない。画面に出たところを見る

### 4.11 「あとで見る」の同期（`sync/`、Android は `sync/`）

PC が待つ側、スマホが探す側。同じ LAN の IPv4 だけで通信する。

- **つなぐ**：PC が QR コードを出すたびに、新しい鍵（256 ビットの乱数）を作る。中身は `snacchi-sync:1:<ポート>:<鍵>:<PC のアドレス>`。最初の通信でつないだ端末になり、QR コードは閉じる。設定を閉じたときも、使っていない鍵は捨てる。鍵は `sync.json`（`workspace.json` の隣、Android はアプリ専用の領域）に置き、設定の書き出しには入れない
- **探す**：スマホが、前に見つけたアドレスとブロードキャストに `hello` を UDP で送る。0、0.6、1.5 秒の 3 回送り、3 秒であきらめる。自分のサブネットの外のアドレスには送らない。`hello` は乱数とその HMAC だけなので、よその Wi-Fi に出ても、誰のものかは分からない。mDNS は、待ち受けの登録とマルチキャストの許可が要り、名前が周りに見えるので使わない
- **探しすぎない**：`Syncer` を呼ぶのは、アプリを開いたとき、「あとで見る」の一覧を開いたとき、利用者が一覧かプロファイルを変えたとき、PC の知らせが届いたとき、「今すぐ同期」だけ。タイマーと Wi-Fi の変化では動かさない。うまくいかなかった時刻を `sync.json` に残し、15 分は自動で試さない（アプリを終了しても続く）。Wi-Fi につないでいないときは何も送らないので、数えない
- **PC の知らせ**（1.4.0 から）：PC は自分から同期を始められないので、変えたときと起動したときに、スマホへ `news` を UDP で送る。スマホはそれを見て同期を始める。中身は時刻と乱数とその HMAC だけで、5 分より古いものと同じものの 2 回目は使わない。スマホは snacchi を開いている間だけポート 47615（使われていれば空いているもの）で待ち、番号を `Request` の `listen` で伝える。届かなければ、次に開いたときに同期する
- **相手を確かめる**：`hello` と `here` は、どちらも鍵の HMAC-SHA256 が付いている。PC は、合う鍵がなければ何も返さない。TCP でも同じやり取りをし、両方の乱数から、その回の向きごとの鍵を作って AES-256-GCM で送る。古い通信を送り直しても通らない。鍵が後で漏れると記録した通信も読めるが、鍵は一覧と同じ場所にあるので、守れるものは変わらない
- **やり取り**：スマホが一覧と削除の記録を送り、PC が合わせて返す。スマホは保存し終えてから「済んだ」と返し、PC はそこで伝えた削除の記録を消す。途中で切れても、次に同じところからやり直せる。続けて、相手にない小さな画像を 1 枚ずつ送り合う
- **合わせ方**（`list.rs`、`ReadLater.kt`）：URL ごとに、追加と削除の新しいほうを使う。`adapters/fixtures/sync/merge-cases.json` で突き合わせる。同じ秒の操作でも順番が分かるように、削除の時刻は追加より前にせず、入れ直しは削除より後にする。知らないサイトの投稿も、中身のまま運ぶ
- **タグ**（1.3.0 から）：タグも、投稿と同じ一覧の 1 件として持つ（§4.12）。合わせ方、削除の伝え方、記録の消え方は、投稿と同じ
- **削除の記録**：`read-later.json` の `deleted` に、URL と時刻だけを持つ。PC は、まだ伝えていない端末の ID も持ち、空になったら消す。伝えていない端末からの投稿だけを消すので、新しくつないだスマホの投稿は、前の削除では消えない。同期がオフの間は残さず、オフにしたら捨てる。90 日で捨てる
- **時計**：5 分より大きくずれていたら、PC は何も変えずに断り、スマホが知らせる
- **バージョンの違い**（1.3.1 から）：スマホは `Request` に、PC はどの返事にも `version` を付ける。違っても、読める限りは同期する（1.2.0 と 1.3.0 は、どちらが古くても同期できることを確認した）。違えば、どちらを更新すればよいかを両方の設定に出す。相手の送ったものを読めないとき、PC は `unreadable` を返し、スマホは同期できなかった理由として出す。`version` のない相手は 1.3.0 以前とみなす。1.3.0 までのアプリは、読めない返事を「同期が途中で止まりました」としか出せない。**`version` の名前と場所、`hello` と `here`、暗号化は変えない。** 変えると、相手には PC が見つからないか、途中で切れたとしか分からない
- **ポート**：TCP と UDP の 47615。使われていれば空いているものを選んで覚える。つないだスマホがあるときは変えず、設定に理由を出す
- **QR コードの読み取り**：zxing-android-embedded。端末の中だけで読み、Google Play 開発者サービスが要らない。Android 17 からは、LAN との通信に `ACCESS_LOCAL_NETWORK`（「付近のデバイス」）の許可が要るので、読み取る前に聞く。読み取る画面は、ライブラリでは横向き固定なので、マニフェストで上書きし、開いたときの向きのままにする
- **動作確認**：debug ビルドで `SNACCHI_SYNC_HOST=10.0.2.2` を付けると、PC の中だけで待ち（ファイアウォールの確認が出ない）、QR コードの中身を標準エラーに出す。エミュレーターには `adb shell am start -n app.snacchi/.MainActivity --es sync_code <中身>` で渡せる

### 4.12 「あとで見る」のタグと検索（`read_later/`、Android は `ReadLater.kt`）

`read-later.json` の `posts` に、投稿のほかに次の 2 種類を入れる。1.2.0 は「知らないサイトの投稿」として中身のまま運び、一覧には出さないので、間に 1.2.0 の PC があっても、タグの定義と削除が伝わる。

```jsonc
// 投稿。name は投稿者の表示名（なければ null）。edits のキーはタグの url
{ "site": "x", "url": "https://x.com/…", "account": "sample", "name": "さんぷる", "text": "…", "thumb": null, "saved_at": 100,
  "edits": { "tag:0123456789abcdef": { "v": true, "at": 150 } } }
// タグ。saved_at は、edits の中でいちばん新しい at
{ "site": "tag", "url": "tag:0123456789abcdef", "saved_at": 300,
  "edits": { "name": { "v": "イベント", "at": 100 }, "color": { "v": "red", "at": 300 }, "used": { "v": true, "at": 150 } } }
// 並べ方。1 件だけ。まだ変えていなければ、ない
{ "site": "tag_order", "url": "tag-order", "saved_at": 400,
  "edits": { "manual": { "v": true, "at": 400 }, "order": { "v": ["tag:…", "tag:…"], "at": 400 } } }
```

- **`edits`**：後から変えられる値と、変えた時刻（UNIX 時間の秒）。変えるときの `at` は、今の時刻と「前の `at` ＋ 1」の大きいほう。タグの付け外しでは投稿の `saved_at` を変えない（並び順と日付が変わるため）
- **合わせ方**：`saved_at`、本文などは、`saved_at` が新しいほうを使う（§4.11 と同じ）。`name` は、そちらになければもう片方のものを使う。`edits` はキーごとに `at` が新しいほうを使い、`saved_at` が古いほうからも受け取る。`at` が同じで値が違えば、PC のものにそろえる（PC は変えず、スマホは受け取る）。`adapters/fixtures/sync/edits-cases.json` で突き合わせる
- **外したタグ**：`v` を `false` にして残す。消すと、まだ付いている端末から戻るため。投稿を削除すれば一緒に消える
- **タグの番号**：`tag:` ＋ 名前の SHA-256 の頭 8 バイト（16 進）。同期の前に 2 台で同じ名前のタグを作っても、1 つになる。その番号のタグが名前を変えて残っていれば、`名前 ＋ 改行 ＋ 2`、`3`… の SHA-256 にする。名前は、改行や続く空白を 1 つの空白にし、30 文字まで。同じ名前のタグは作れず、同じ名前には変えられない
- **タグの削除**：付いている投稿すべてから外し（`v` を `false`）、タグの 1 件を投稿と同じように削除する。削除より後にほかの端末で使ったタグは残る。定義のない番号が投稿に付いていても、画面に出さず、消しもしない（定義だけ後から届くことがあるため）
- **並び**：「最近使った順」は `used` の新しい順（付けたときと作ったときに変わる。見ただけでは変わらない）、同じなら番号の順。「手動」は `order` の順で、そこにないものは後ろに最近使った順で続ける。手動に初めて切り替えたときは、そのときの並びを `order` にする。画面では、一覧を開いたときの並びを使い、開いている間は動かさない（手動で動かしたときと、並べ方を切り替えたときを除く）。新しく作ったタグは後ろに足す
- **色**：`design/tokens.json` の `tag` の名前。色なしは `null`。知らない名前は色なしとして出す
- **絞り込みと検索**：タグ（すべて含む、どれかを含む、タグなし）、SNS、検索の言葉を、すべて満たす投稿を出す。検索は、投稿者の名前、`@ID`、保存してある本文、タグの名前のどれかに、前後の空白を除いた言葉がそのまま入っているもの。大文字と小文字は区別しない。`adapters/fixtures/later-view.json` で突き合わせる。「すべて含む」か「どれかを含む」かは、端末ごとに覚えて同期しない

### 4.13 プロファイルの同期（`workspace/share.rs`、Android は `SharedProfiles.kt`）

§4.11 の同じ通信で、`Request` と `merged` の返事に `profiles` と `sync` を足して送る（1.4.0 から）。`profiles` は SNS、名前、アイコンと変えた時刻、`web` だけは URL。ログイン情報は送らない。

- **何を同期するか**（`sync`、`SyncChoices`）：「あとで見る」、プロファイル全体、プロファイルごとのオンとオフに、変えた時刻を付けて `workspace.json` に持つ。どちらの端末で変えても、項目ごとにあとのほうを使い、同じ秒なら PC のものにする。設定の書き出しには入れない。初期値は `SyncChoices::default`（Android は `SyncChoices()`）で、「あとで見る」はオン、プロファイルはオフ。選んだことのないプロファイルは同期しない
- **選べるプロファイル**：この端末のものと、前の同期で相手から届いた一覧（`sync.json` の端末ごと）を合わせて設定に出す。そのため、同期しないものも名前などは送る
- **同じプロファイルかどうか**：SNS と名前で決める（大文字と小文字は区別しない）。ID は端末ごとに違うので送らない。届いたものに同じ名前が 2 つあれば、どちらも使わない
- **追加**：オンのものがこの端末になければ、プロファイルと、今のセットのカラムを 1 つ作る。カラムを閉じただけなら、作り直さない
- **名前の変更**：新しい名前をオンにし、前の名前を `was` に残す。受け取った側は、`was` のどれかを同期していれば、その名前を変える。変えないものが使っている名前には変えられない。同期する前に、X を削除してから Y を X に変えると、相手では元の X が残り、Y は同期しないものとして残る（間違って消すより、残すほうを選ぶ）
- **削除**：`deleted` として残し、受け取った側は、その名前を同期しているときだけ、ログイン情報ごと削除する。同期していなかった同じ名前のものや、先にオフにしたものは消さない。プロファイル全体がオフの間と、どの端末ともつないでいない間の削除は `off` にして、相手には伝えない。プロファイル全体を最後にオンにするより前の削除も使わない。はじめて同期する相手とは、PC が `deleted` を `off` に読み替え、つなぐ前の削除で消えないようにする
- **記録の消え方**：この端末にないプロファイルの選択と削除の記録は、90 日で捨てる（§4.11 の削除の記録と同じ）。90 日より長く同期していなかった端末からは、削除したものが戻ることがある
- **全体をオフにしたとき**：`profiles` と、プロファイルごとの選択を見ないので、どちらも変わらない。オンに戻すと、選んであったものから再開する
- **アイコン**：持ち主はカラムのまま変えず、変えた時刻を `icon_at` に持つ。相手には、そのプロファイルのカラムで最後に選んだものを伝える。受け取った側は、`icon_at` が新しければ、伝えているものと同じアイコンのカラムだけを変える。わざと別のアイコンにしたカラムを上書きしないため。時刻のないアイコン（1.3.1 までに選んだもの）は、いちばん古いとみなす
- **もう 1 回の同期**：スマホは、PC に合わせて自分のものが変わったら、それを伝えるために続けて 1 回だけ同期する
- **古いバージョンが相手のとき**：1.3.1 までの PC もスマホも、知らない `profiles` と `sync` を読み飛ばすので、「あとで見る」は今までどおり同期できる。`sync` のない相手とは、プロファイルについて何もしない
- 知らないサイトのものは 1 件ずつ捨てる。PC での反映は、WebView に関わるのでメインスレッドで行う
- 決まりは `adapters/fixtures/sync/` の `profile-cases.json`（アイコン）と `choice-cases.json`（オンとオフ、追加、名前、削除）で突き合わせる

## 5. 枠の UI（`desktop/src`）

- React + Vite。Claude Design の試作は HTML/React で出るので、それを移しやすい
- 状態は持たない。`workspace_changed` と `column_status` を受けて描くだけ。入力は `apply` などの命令にして送る
- カラムのヘッダーと、中身の入る空き枠を描き、空き枠の位置を `report_layout` で知らせる

## 6. Android 版（`android/`）

Windows 版と同じ分け方を Kotlin で書く。作るのは Windows 版の試作の後。

| Windows（Rust） | Android（Kotlin） |
|---|---|
| `workspace` | `workspace`（ViewModel が持つ。同じ命令の形） |
| `site_host` | `site`（WebView を Compose の `AndroidView` で置く。プロファイルは androidx.webkit の Profile API） |
| `adapter_bridge` | `adapter`（`evaluateJavascript`） |
| `lifecycle` | `lifecycle`（同じ状態遷移。`onPause` と破棄） |
| `media` | `media`（保存先は MediaStore） |
| 右クリック | 長押し（`HitTestResult` と座標をアダプタへ） |

試作（2026-12-22、エミュレーターの Android 17、WebView 149）で確かめたこと：

| 確認したこと | 結果 |
|---|---|
| 同じサイトの別アカウント | `ProfileStore` と `WebViewCompat.setProfile` で、Cookie と localStorage が分かれる |
| アダプタの共有 | `adapters/dist/*.js` を assets に入れ、`addDocumentStartJavaScript` で注入する。Windows 版と同じものがそのまま動く。座標は「タッチした位置 ÷ `WebView.scale`」 |
| 長押し | Chiact の画像で、投稿の URL、投稿者の ID、押した画像の番号が取れる。入力欄では OS の文字選択に任せる |
| 裏に回したとき | 常駐サービス（`specialUse` の Foreground Service）があれば、Doze 中でも通信、再読み込み、`newItems()` が動く。なければ、数秒で通信が止まり、ほかのアプリを使って画面を消すとプロセスが凍結される |

- WebView の持ち主は Activity ではなく `AppState`（アプリと同じ寿命）。折りたたみの開閉や画面の作り直しでも、ページを読み込み直さない
- 幅 600dp 以上は横並び、未満は 1 カラム。横並びのカラムの幅は、1 本 300dp 以上で画面にちょうど収まる数に割る（Windows 版の `width_px` は使わない）。横並びで最後に触ったカラムを、閉じたときに見せる
- 画面の作り直しでは、新しい Activity の `onStart` が古いほうの `onStop` より先に来ることがある。表に出ているかは数で数える
- Service Worker の通信では、自分のサイトの Cookie も「よそのサイト」の扱いになり、既定では捨てられる。Chiact はログインの照合の Cookie（`oauth_state`）をそこで受け取るので、Chiact と、URL を指定したカラムだけ `setAcceptThirdPartyCookies` をオンにする
- パスワードの入力補助は、WebView を作ったときの Context の画面とだけつながる。アプリの Context で作ると、候補は出ても、指紋などの確認のあとに入らない。画面があるときは、必ずその画面の Context で作る
- 入力補助は、画面にある WebView を全部読む。いま使っているカラムだけが中身を渡す（`onProvideAutofillVirtualStructure`）
- 拡大率：WebView には設定がないので、ページの `meta viewport` を差し替えて、計算上の幅を「カラムの幅 ÷ 拡大率」にする（`PageZoom`）。幅を省くと 980 とみなされるので、必ず伝える。幅が変わったら計算し直す。100% のときはサイトに何もしない（X と Chiact の広いカラムを除く）
- X は、いつもスマホ用の画面（メニューが下）で出す（`PhoneLayout.kt`）。X が左側のメニューに変える条件は 2 つあり、両方を避ける
  - **`screen.width` と `screen.height` がどちらも 500 以上**：ログイン後の画面。カラムの幅、拡大率、User-Agent は関係ない（2026-12-30、X が公開しているスクリプトで確認。実機では、`Mobile` の付いた User-Agent でも、拡大率を変えても左側のままだった）。開いた Fold は当てはまるので、`screen` の大きさとしてカラムの大きさ（幅は 499 まで）を答える。閉じた画面では何も変えない。CSS の `device-width` は本当の画面の値のまま（X は使っていない）
  - **ページの幅が 512 px 以上**：ログイン前の新しい画面。ログイン後もこちらに移るかもしれないので、広いカラムでは、等倍の幅を 499 px までにして、その分だけ拡大する。カラムは 600dp までなので、拡大は約 1.2 倍まで。カラムの拡大率はその上に掛ける
  - ほかの SNS は、同じ幅なら User-Agent の `Mobile` の有無で画面が変わらなかった（2026-12-30、ログインなしで確認）
- Chiact は、幅が 600 px 以上だと左側のメニューに変える。開いた画面にカラムが 1 本だけのとき（600dp）に当たるので、X と同じ方法で 599 px までにする
- 再読み込みの間は、前の画面の写しを WebView の上に重ねる（`ReloadCover`）。写しは `PixelCopy` で撮る。外す決まりは Windows 版と同じ（§2.4）。触れた指は、そのまま下のサイトに渡る
- サイトの上の横スワイプでカラムを切り替える。指を置いた場所の横の動きをサイトが使うかを、アダプタの `swipeFree(x, y)`（`adapters/src/common/swipe.ts`）に聞く。`touch-action` の宣言、横スクロールできる箱、`transform` で送る部品、ダイアログ、入力欄、動画の上では、サイトに任せる。動画は、シークバーなどが重なっていても分かるように、位置で見分ける。画像や動画を大きく開いている間は、どこに触れてもサイトに任せる（URL で見分ける）。はっきり横に動いたときだけ引き取り、サイトには「取り消し」を渡す（`SwipeTracker`）
- 横並びの画面では、カラムの列（`horizontalScroll`）がサイトより先に指の動きを見るので、そのままだと縦スクロールの途中でも、横に 8dp ずれただけで列に取られる。指の動き始めで縦か横かを決め、縦なら指を離すまでサイトに任せる（`DragAxis`。操作感は、この中の 3 つの値で調整する）。サイトの中の横へ送れる場所でも、はっきり横に動かすと列が動く
- どこかのカラムが、指で始めた縦スクロールや、その慣性で動いている間は、ほかのカラムやその名前の行に触れた指ではカラムの列を動かさない。途中で止まっても、その指を離すまでは動かさない。動いているかは `onScrollChanged` で見る（`VerticalMotion`。止まったとみなす基準は、この中の `STEP` と `WAIT` で調整する）。動いているカラムの列に触れて止めた指のように、ページに届かない指は数えない（離れたことが分からず、横に動かせないままになる）。画面に最初の指が触れたときに前の指の記録を消し、慣性は長くても 4 秒で終わったとみなす。自動更新などでページが動いた分は数えない。ページの中の箱だけが動く慣性は、アプリからは見えないので数えない
- カラムの列を横に動かすと、WebView は 1 コマごとに描き直される（8 カラムで、1 コマに 4〜5 回）。動いている間だけ、画面の外のカラムを描かない（`skippedOffScreen`）。止まっている間も描かないと、ページの `requestAnimationFrame` が毎秒 4 回ほどに減る。カラムの角丸の `clip` は、WebView を別の面に描く分だけ重いが、外すと、画面に入ってきたカラムの文字が数コマ欠けるので残す（2027-01-02、仮想端末で確認）
- 画面を消すと CPU も眠るので、`AlarmManager.setAndAllowWhileIdle` で短く起こす。OS は頼んだ時間の最大 75% まで遅らせるので、間隔の 4/7 で頼み、いちばん遅れても間隔に収める。眠っている間は、OS が間隔を 9 分ほどに延ばすことがある
- 投稿の本文：長押しのとき、`resolveAt` と一緒に `textAt` を呼ぶ。サイトが受け取ったデータの全文を優先し（X と Chiact は、一覧では長い本文を途中までしか見せない）、なければ画面の文字を読む。長すぎる文字（10 万字超）は、クリップボードに渡すとアプリが落ちるので捨てる
- 保存先は `Destination` が受け持つ。選んだフォルダ（`ACTION_OPEN_DOCUMENT_TREE` の URI を `save_root` に入れ、許可を持ち続ける）か、空なら `Pictures/snacchi`（MediaStore）。MediaStore では、同じ名前の判定は、自分が保存したファイルだけが対象（入れ直すと見えなくなる）
- 新着の通知がオンのカラムがある間だけ、常駐サービスを動かす。自動更新だけのカラムは、アプリが裏に回ったら止める。常駐中は通知が 1 つ出る（OS の決まり）。払えば消え、サービスが動いている間は出し直さない。押すと snacchi が開く。端末の設定で通知の種類「新着チェック中の表示」をオフにすれば、ずっと出ない（アプリからはオフにできない）。どちらでもサービスは動き続ける
- 通知がオンのカラムは、見えなくなって「休止するまで」の時間（既定は 5 分）が過ぎたら、読んでいる途中でも読み込み直し、投稿を開いていれば一覧に戻る。そうしないと、更新が見送られ続けて新着を数えられない。書きかけの文がある間は、どちらもしない
- 通知がオンのカラムのページには、裏でも「見えている」と伝える（`onWindowVisibilityChanged`）。隠れたと知ったページは、タイマーが間引かれ、描画も止まる
- 通信の失敗でページを読み込めなかったら、1・2・4・8 秒おいて読み込み直し、それでもだめなときだけ失敗の画面を出す（`Reconnect`）。裏から戻った直後は、通信がまだ使えないことがある。裏で失敗したカラムは、見えたときにはじめから試し直す。裏で動き続けるカラムは、あきらめたあとも 1 分おきに試す。証明書の誤りなど、待っても直らない失敗はすぐに知らせる
- 裏に回ったあとの電池の減り方と、メーカー独自の省電力の影響は、実機で確かめる
- ログインを終えてサイトの画面に移ったら、WebView の履歴を消す（`LoginHistory`）。「戻る」でログイン画面に戻らないように。終えたかどうかは、履歴の URL で見分ける。途中で開く規約などのページでは消さないので、ログインの途中は前の段階に戻れる。Bluesky と Misskey（ログインの画面で URL が変わらない）と、URL を指定したカラム（どんなサイトか分からない）では何もしない。くるっぷの URL は確かめておらず、よくある形で見分けている
- ほかのアプリで押したリンク：`AndroidManifest.xml` の `ACTION_VIEW` で受け取り、「共有」と同じ流れで開く（`openPressed`）。ただし、そのサイトのカラムがなければ、追加を勧めずに既定のブラウザで開く（押した人は読みたいだけなので）。相手のサイトに確認ファイルを置けないので、利用者が端末の「デフォルトで開く」でドメインを選んだときだけ届く。同じドメインを確認済みの公式アプリがあれば、先にそちらで外してもらう
  - 受け取るのは、投稿、プロフィール、検索などの URL だけ。OAuth やメールの確認のリンクを横取りすると、始めたブラウザに戻れず、ログインが終わらない。Chiact とくるっぷのプロフィールは URL の形を確かめていないので、投稿だけにする
  - パスだけでは分けきれないログインの URL（`x.com/login`）は、既定のブラウザを名指しして渡す。ふつうの `ACTION_VIEW` で渡すと、また snacchi に届いて繰り返す
  - カラムの中から外に開くリンク（`openOutside`）は、これまでどおり OS に任せる。利用者が選んだサイトなら snacchi のそのサイトのカラムで開き、そこからは `loadUrl` で読み込むので、もう一度外に出ることはない
- 日本語入力は、実機とエミュレーターで人が確かめる

### 6.1 アプリの更新（`update/`）

流れは §4.8 と同じ。違うのは次の点。

- 新着の通知のための常駐があるとアプリが終わらないので、起動時だけでなく、画面を開いたときにも 6 時間以上あけて確かめる
- 新しい版を知らせるダイアログは、設定やメニューなど、ほかのものを開いている間は待つ。OS の確認でやめたあとは、項目と点だけが残る
- 更新の項目は、設定のほかに「…」のメニューと、カラムが無いときの画面にも出す。点は、スマホの幅ではツールバーの「…」、広い幅ではサイドバーの設定のボタンに付ける
- APK は `PackageInstaller` のセッションに直接書き、hash が合ったものだけを OS に渡す。OS は、パッケージ名と署名が同じで、版が新しいものだけを入れる
- OS の確認：`UPDATE_PACKAGES_WITHOUT_USER_ACTION` と `USER_ACTION_NOT_REQUIRED` を付けると、自分の更新では省ける（[公式の条件](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams#setRequireUserAction(int))）。最初の 1 回だけ「このアプリからのインストールを許可」と更新の確認が出る
- **Google Play プロテクトは別に止めることがある。** Play ストア入りの Android 17 のエミュレーターでは、2 回目以降もそのたびに「この開発者のアプリは初めて見る」と出て、「詳細」から進む必要があった（2026-12-25、デバッグ用の鍵）。アプリからは省けない
- 入れ替えると OS がアプリを終わらせ、画面を開いていれば開き直す（Android 17 で確認）。常駐は `MY_PACKAGE_REPLACED` で始め直す

## 7. テスト

- **アダプタ**：各サイトのページを保存した HTML と API の応答を見本にして、`resolveAt` などの結果を確かめる（vitest + jsdom）。サイトの仕様が変わったら、見本を撮り直してテストを直す
- **見本データの共有**：`adapters/fixtures/` に次を置き、Rust と Kotlin の両方のテストで読む
  - `resolve/*.json`：アダプタが返す結果の見本。両 OS の型に変換できること、検査で弾くべきものが弾かれること
  - `filename-cases.json`：ファイル名の組み立ての入力と期待する結果
  - `sites.json`：サイトごとの、最初に開く URL と、許すホスト
  - `web-addresses.json`：カラムの追加で入れた URL の読み取り
  - `login-history.json`：ログインを終えたと見なす履歴と、見なさない履歴
  - `update-cases.json`：リリースの応答から選ぶ版と、`SHA256SUMS.txt` の読み方
- **Rust**：`workspace::apply`、`lifecycle::step`、`render_filename`、`adapter_bridge` の検査は純粋な関数なのでユニットテストで確かめる。`site_host` は試作で実機を動かして確かめる
- **Android**：画面や WebView を使わない処理を、ユニットテストと Android Lint で確かめる。CI でエミュレーターは動かさない。起動に時間がかかって不安定になりやすく、不具合の多いサイトの表示やログインは、どのみち本物のサイトでしか確かめられないため

## 8. 試作の結果

Windows 版の試作は `proto/windows-webview` ブランチの `prototypes/windows-webview/`（使い捨て）。計測のログは同じ場所の `out/` にある。試作の環境は 60 Hz、表示倍率 100%、リリースビルド。

| 確かめたこと | 結果 | 反映先 |
|---|---|---|
| Tauri のウィンドウに WebView2 を置く | 動く。重なり順と入力先の復元に手当てが要る | §2.2.1 |
| 8 カラムの横スクロール | コンテナ方式なら位置合わせは中央値 1.25 ms、ずれは 1 フレーム以内 | §2.2.1 |
| 1 つの環境の中のプロファイル | Cookie がプロファイルごとに分かれる | §2.2 |
| 休止 | `TrySuspend` は成功する。メモリは 2 割ほどしか減らない | §4.4 |
| 右クリックからアダプタへ | 動く。座標の変換式を直した | §4.5 |
| 日本語入力（IME） | 動く（手動で確認） | — |
| 実際の X | ログインした状態で動画の投稿を右クリックすると、最高画質の mp4 の URL が返る。その mp4 はログインなしで取得でき、映像（H.264）と音声（AAC）が入っていた。画像の `mediaId` は取れていなかったので、本実装では画像の URL から取り出す | §3 |

まだ確かめていないこと：

- 実際の表示倍率 125%・150% の画面（試作では倍率を強制して確かめただけ）
- `<video controls>` の操作バーの上での右クリック（1 回の試行でイベントが来なかった）
