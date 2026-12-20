// タイムラインの一覧 API（/api/pommu/posts?...&type=public など）の記録。
// Pommu は自動更新も通知もないので、新着の数は同じ一覧をこちらから取り直して数える（newItems）。
import type { StoredPost } from "./store";

const LIST_PATH = "/api/pommu/posts";
const PROBE_INTERVAL_MS = 60_000;

export class Timeline {
  private seen = new Set<string>();
  private listUrl: URL | null = null;
  private ageCategory = "1";
  private count = 0;
  private probedAt = 0;
  private probing = false;

  constructor(private readonly win: Window & typeof globalThis, private readonly fetchFn: typeof fetch) {}

  onResponse(url: URL, posts: StoredPost[]): void {
    if (url.pathname !== LIST_PATH) return;
    const age = url.searchParams.get("ageCategory");
    if (age && /^\d$/.test(age)) this.ageCategory = age;
    if (url.searchParams.has("nextCursor")) {
      for (const p of posts) this.seen.add(p.postId);
      return;
    }
    // 先頭から取り直した一覧。いま見えている範囲の基準にする
    const base = new URL(url.href);
    this.listUrl = base;
    this.seen = new Set(posts.map((p) => p.postId));
    this.count = 0;
    this.probedAt = Date.now();
  }

  // 最初の描画に埋め込まれた一覧（API を呼ばずに表示される）
  onInitialPosts(posts: StoredPost[]): void {
    if (this.listUrl) return;
    for (const p of posts) this.seen.add(p.postId);
    const type = new URLSearchParams(this.win.location.search).get("tab") ?? "public";
    if (type !== "public" && type !== "all") return; // 「フォロー中」などは API の形が確かめられていない
    const u = new URL(LIST_PATH, this.win.location.origin);
    u.search = `?ageCategory=${this.ageCategory}&limit=30&type=${type}`;
    this.listUrl = u;
    this.probedAt = Date.now();
  }

  // 前回までに数えた新着の数を返し、間が空いていれば次の確認を裏で始める（同期関数のため）
  newItems(): number {
    const base = this.listUrl;
    if (base && !this.probing && Date.now() - this.probedAt >= PROBE_INTERVAL_MS) {
      this.probing = true;
      this.probedAt = Date.now();
      const u = new URL(base.href);
      u.searchParams.set("ageCategory", this.ageCategory);
      this.fetchFn(u.href, { credentials: "same-origin" })
        .then((r) => (r.ok ? r.json() : null))
        .then((j: unknown) => {
          if (this.listUrl !== base || !j) return;
          this.count = idsOf(j).filter((id) => !this.seen.has(id)).length;
        })
        .catch(() => {})
        .finally(() => {
          this.probing = false;
        });
    }
    return this.count;
  }
}

function idsOf(j: unknown): string[] {
  const posts = typeof j === "object" && j !== null ? (j as { posts?: unknown }).posts : null;
  if (!Array.isArray(posts)) return [];
  const out: string[] = [];
  for (const p of posts) {
    const id = (p as { post?: { id?: unknown } } | null)?.post?.id;
    if (typeof id === "string" && /^[0-9a-f]{64}$/.test(id)) out.push(id);
  }
  return out;
}
