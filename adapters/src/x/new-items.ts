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

// ホーム上部のタブでリストを出している間（onListTab）は、読み込み直すとタブが「おすすめ」などに戻るので、X の「新しいポストを表示」だけで更新する。
// 見送り（busy）と答えると、しばらく見ていないときにアプリが読み込み直すので、更新したものとして扱う
export function refresh(doc: Document, opened: boolean, onListTab = false): RefreshResult {
  const result = refreshPage(doc, opened, findPill(doc));
  return onListTab ? "done" : result;
}
