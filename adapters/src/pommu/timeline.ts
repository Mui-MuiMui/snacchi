// 画面に出ているタイムラインの、いちばん上の一覧の記録。新着を数えるのに使う（common/unread.ts）
import type { StoredPost } from "./store";

const LIST_PATH = "/api/pommu/posts";

export class Timeline {
  private latest: StoredPost[] = [];

  onResponse(url: URL, posts: StoredPost[]): void {
    if (url.pathname !== LIST_PATH || url.searchParams.has("nextCursor")) return; // 続きは古い投稿なので要らない
    this.latest = posts;
  }

  // 最初の描画に埋め込まれた一覧（API を呼ばずに表示される）
  onInitialPosts(posts: StoredPost[]): void {
    if (this.latest.length === 0) this.latest = posts;
  }

  // 投稿の日時（"2026-01-01 10:00:00" の形）
  stamps(): number[] {
    return this.latest.map((p) => Date.parse(p.createdAt.replace(" ", "T")));
  }
}
