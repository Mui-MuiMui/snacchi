import type { PostRef, ResolveResult } from "../protocol";

// 押してから、いいねが付くのを待つ時間。Chiact は、押したあとに一覧からリアクションを選ぶことがある
const WAIT_MS = 120_000;
// アプリは 1 秒ごとに聞く。これより長く聞かれていなければ、保存はオフとみなして見張らない
const WATCHED_MS = 10_000;

export interface LikeRule {
  // いいねを付ける操作なら、いいねの状態が分かる範囲の要素。そうでなければ null
  target(e: Event): Element | null;
  isLiked(target: Element): boolean;
  post(target: Element): ResolveResult;
}

// 利用者がいいねを付けた投稿を覚えておき、アプリに渡す。
// 押す前にいいねが付いていた投稿は覚えない。押しても付かなかったとき（ログインしていないなど）や、すぐに取り消したときは渡さない
export class Likes {
  private asked = -Infinity;
  private waiting: { target: Element; post: PostRef; since: number }[] = [];

  constructor(
    win: Window,
    private readonly rule: LikeRule,
    byUser: (e: Event) => boolean = (e) => e.isTrusted,
  ) {
    const watch = (e: Event): void => {
      if (byUser(e) && Date.now() - this.asked < WATCHED_MS) this.press(e);
    };
    // サイトの処理より先に見る。いいねが付く前の状態を知るため
    for (const type of ["click", "keydown"]) win.addEventListener(type, watch, { capture: true, passive: true });
  }

  private press(e: Event): void {
    const target = this.rule.target(e);
    if (!target || this.rule.isLiked(target)) return;
    const found = this.rule.post(target);
    if (!found.ok || found.post.media.length === 0) return;
    this.waiting = this.waiting.filter((w) => w.post.postId !== found.post.postId);
    this.waiting.push({ target, post: found.post, since: Date.now() });
  }

  take(): PostRef[] {
    this.asked = Date.now();
    const liked = this.waiting.filter((w) => this.rule.isLiked(w.target));
    this.waiting = this.waiting.filter((w) => !liked.includes(w) && this.asked - w.since < WAIT_MS);
    return liked.map((w) => w.post);
  }
}

// 押された要素から外へたどって、selector に合うもの
export const clicked = (e: Event, selector: string): Element | null =>
  e.type === "click" && e.target instanceof Element ? e.target.closest(selector) : null;
