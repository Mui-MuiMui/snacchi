import type { RefreshResult } from "../protocol";
import { refreshPage } from "./refresh";

const KEY = "__snacchi_read";
const TOUCHES = ["pointerdown", "wheel", "keydown", "touchstart"] as const;

// 前に見たときより新しい投稿の数。通信はせず、ページに出ている投稿だけで数える。
// どこまで見たかを sessionStorage に置くので、アプリが再読み込みしても続きから数えられる。
// ページに触ったら、そのページで見えるものは見たことにする
export class Unread {
  private touched = false;

  // stamps: 一覧にある投稿の新しさ（大きいほど新しい）。まだ読み込めていなければ空。feed: 一覧の見分け
  constructor(
    private readonly win: Window,
    private readonly stamps: () => number[],
    private readonly feed: () => string,
  ) {
    const touch = (): void => {
      this.touched = true;
      this.count();
    };
    for (const type of TOUCHES) win.addEventListener(type, touch, { capture: true, passive: true });
  }

  // まだ数えられなければ null
  count(): number | null {
    const stamps = this.stamps().filter(Number.isFinite);
    if (stamps.length === 0) return null;
    const read = this.load();
    const feed = this.feed();
    const mark = read[feed];
    if (mark !== undefined && !this.touched) return stamps.filter((s) => s > mark).length;
    read[feed] = Math.max(mark ?? 0, ...stamps);
    this.save(read);
    return 0;
  }

  // pill: サイトが出す「新しい投稿を表示」の部品。押すと、再読み込みせずに一覧へ足される
  refresh(opened: boolean, pill: HTMLElement | null = null): RefreshResult {
    this.count();
    const result = refreshPage(this.win.document, opened, pill);
    if (result === "done") this.touched = false; // これから足される投稿は、まだ見ていない
    return result;
  }

  private load(): Record<string, number> {
    try {
      const v: unknown = JSON.parse(this.win.sessionStorage.getItem(KEY) ?? "{}");
      if (typeof v !== "object" || v === null) return {};
      return Object.fromEntries(Object.entries(v).filter(([, n]) => typeof n === "number"));
    } catch {
      return {};
    }
  }

  private save(read: Record<string, number>): void {
    try {
      this.win.sessionStorage.setItem(KEY, JSON.stringify(read));
    } catch {
      // 置けなければ、次の再読み込みで数え直しになるだけ
    }
  }
}
