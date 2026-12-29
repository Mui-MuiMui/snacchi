export const PROTOCOL_VERSION = 1;

// web：利用者が URL を指定したカラム。サイト専用の機能は使わない
export type SiteId = "x" | "bluesky" | "pommu" | "chiact" | "mixi2" | "crepu" | "misskey_io" | "threads" | "web";

export type MediaRef =
  | { kind: "image"; index: number; mediaId: string | null; url: string; ext: string; fallbackUrl?: string } // fallbackUrl: url がエラーのときに取る先。形式は ext と同じ
  | { kind: "video"; index: number; mediaId: string | null; url: string; ext: "mp4" };

export interface PostRef {
  site: SiteId;
  postId: string;
  account: string; // アカウント名（ID）。表示名ではない
  url: string | null; // 正規化した投稿 URL（追跡用パラメータなし）。分からなければ null で、コピーの項目を出さない
  media: MediaRef[]; // 投稿内のすべてのメディア。元のサイズの URL
}

export type ResolveResult =
  | { ok: true; post: PostRef; hit: number | null } // hit: 座標の下にあったメディアの index
  | { ok: false; reason: "no_post" | "unsupported_page" | "data_missing" };

// done: サイトの操作で更新したか、サイトに任せて読み込み直さない。reload: アプリが再読み込みする。busy: いまは更新しない（読んでいる途中、投稿や画像を開いている、書きかけ）。すぐにまた聞く
export type RefreshResult = "done" | "reload" | "busy";

// アダプタからアプリに送る、ただ 1 つのメッセージ（Windows の chrome.webview.postMessage）。dx は CSS ピクセル
export type ScrollColumns = { type: "scroll_columns"; dx: number };

// 画面に出ている中身の量。page: ページの見分け（読み込み直すと変わる）。amount: 文や画像の量（0 なら空）
export interface Drawn {
  page: number;
  amount: number;
}

// id：リストの番号。まだ分からなければ null
export interface HomeList {
  id: string | null;
}

// アダプタが window.__snacchi に置くもの。すべて同期関数
export interface AdapterApi {
  protocol: typeof PROTOCOL_VERSION;
  site: SiteId;
  resolveAt(x: number, y: number): ResolveResult; // 座標は CSS ピクセル
  textAt(x: number, y: number): string | null; // resolveAt が返す投稿の本文。なければ null
  nameAt(x: number, y: number): string | null; // その投稿の、投稿者の表示名。なければ null
  thumbAt(x: number, y: number): string | null; // その投稿の、画面に出ている 1 枚目の画像か、動画の表紙の URL。なければ null
  newItems(): number | null; // 未読の新着の数。まだ数えられなければ null
  refresh(): RefreshResult;
  hasDraft(): boolean; // 書きかけの文があるか
  swipeFree(x: number, y: number): boolean; // その場所の横の動きを、サイトが使わないか。座標は CSS ピクセル
  columnsMoving(): void; // ほかのカラムの上で始まった横スクロールで、カラムが動いている（Windows）
  homeList?(): HomeList | null; // ホーム上部のタブで出しているリスト。リストでなければ null。URL から分からないサイト（X）だけが持つ
  takeLiked?(): PostRef[]; // 前に呼ばれてから、利用者がいいねを付けた投稿（メディアのあるものだけ）。呼ばれている間だけ見張る。いいねの保存に対応するサイトだけが持つ
  drawn(): Drawn; // 再読み込みのあと、前の画面をいつまで見せておくかを決めるのに使う
  icons(): string[]; // ページが指定しているアイコンの URL（https か data:image/）。先頭から順に試す。多くても 5 つ
}
