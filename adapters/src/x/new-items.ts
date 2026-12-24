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

// X の「通知」のリンクに付いている数字（いいねやフォローも含む）。利用者が X で通知を開くと、X が消す。
// 一覧の新しい投稿は、X が更新のたびに違う並びを返すので数えない。まだ分からなければ null。age: ページを開いてからの時間
export function newItems(doc: Document, age: number): number | null {
  const links = Array.from(doc.querySelectorAll('a[href="/notifications"]'));
  for (const link of links) {
    const n = COUNT.exec(link.textContent ?? "") ?? COUNT.exec(link.getAttribute("aria-label") ?? "");
    if (n) return Number(n[0].replace(/,/g, ""));
  }
  return links.length === 0 || age < SETTLE_MS ? null : 0;
}

export function refresh(doc: Document, opened: boolean): RefreshResult {
  return refreshPage(doc, opened, findPill(doc));
}
