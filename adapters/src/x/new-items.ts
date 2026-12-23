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

export function newItems(doc: Document): number {
  const pill = findPill(doc);
  if (!pill) return 0;
  const n = COUNT.exec(pill.textContent ?? "");
  return n ? Number(n[0].replace(/,/g, "")) : 1; // 件数が書かれていなければ 1 件以上あるとみなす
}

export function refresh(doc: Document, opened: boolean): RefreshResult {
  return refreshPage(doc, opened, findPill(doc));
}
