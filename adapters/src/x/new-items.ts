import { isOnScreen, isShown, refreshPage } from "../common/refresh";
import type { RefreshResult } from "../protocol";

// タイムラインの上に出る「新しいポストを表示」「N 件のポストを表示」の部品。文言と属性は X の画面に依存する
const LABEL = /新しいポスト|件のポストを表示|Show (new|\d[\d,]*) posts?/i;
const COUNT = /\d[\d,]*/;

// 件数のない部品は、新着がなくても見えない場所に置かれていることがあるので、画面の中にあるものだけを信じる
function findPill(doc: Document): HTMLElement | null {
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('[data-testid="pillLabel"], [role="button"]'))) {
    const text = el.textContent ?? "";
    if (LABEL.test(text) && (COUNT.test(text) ? isShown(el) : isOnScreen(el))) return el;
  }
  return null;
}

const SETTLE_MS = 20_000; // 読み込んだ直後は、数字が付く前のことがある

// X の「通知」のリンクに付いている数字（いいねやフォローも含む）。リンクがなければ null、数字がなければ 0。
// 一覧の新しい投稿は、X が更新のたびに違う並びを返すので数えない
function bell(doc: Document): number | null {
  const links = Array.from(doc.querySelectorAll('a[href="/notifications"]'));
  for (const link of links) {
    const n = COUNT.exec(link.textContent ?? "") ?? COUNT.exec(link.getAttribute("aria-label") ?? "");
    if (n) return Number(n[0].replace(/,/g, ""));
  }
  return links.length === 0 ? null : 0;
}

// 未読の通知の数
export class Bell {
  private settled = false; // このページで、数字が付いたことがあるか
  private onPage: boolean; // 通知のページにいるか
  private read = 0; // 通知のページを開いたときに付いていた数字。X が消すまで残ることがある

  constructor(private readonly win: Window) {
    this.onPage = this.isNotifications();
  }

  // まだ分からなければ null
  count(): number | null {
    const n = bell(this.win.document);
    if (n) this.settled = true;
    const was = this.onPage;
    this.onPage = this.isNotifications();
    // 利用者が通知を開いた。開き直しただけのページでは、裏の自動更新かもしれないので、読んだことにしない
    if (this.onPage && !was) {
      this.settled = true;
      this.read = n ?? 0;
      return 0;
    }
    if (n !== null && n !== this.read) this.read = 0;
    if (n === null) return this.read > 0 || (this.onPage && this.settled) ? 0 : null;
    if (n === 0) return this.settled || this.win.performance.now() >= SETTLE_MS ? 0 : null;
    return n === this.read ? 0 : n;
  }

  private isNotifications(): boolean {
    return /^\/notifications(\/|$)/.test(this.win.location.pathname);
  }
}

export function refresh(doc: Document, opened: boolean): RefreshResult {
  return refreshPage(doc, opened, findPill(doc));
}
