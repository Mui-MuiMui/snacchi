export const PROTOCOL_VERSION = 1;

export type SiteId = "x" | "pommu" | "chiact";

export type MediaRef =
  | { kind: "image"; index: number; mediaId: string | null; url: string; ext: string }
  | { kind: "video"; index: number; mediaId: string | null; url: string; ext: "mp4" };

export interface PostRef {
  site: SiteId;
  postId: string;
  account: string; // アカウント名（ID）。表示名ではない
  url: string; // 正規化した投稿 URL（追跡用パラメータなし）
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
  newItems(): number; // 未読の新着の数
  refresh(): "done" | "reload"; // "reload" ならアプリが再読み込みする
}
