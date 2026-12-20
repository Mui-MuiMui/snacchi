// タイムラインの上に出る「新しいポストを表示」「N 件のポストを表示」の部品。
// 文言と部品の属性は X の画面に依存する。実機での確認は #6。
const LABEL = /新しいポスト|件のポストを表示|Show (new|\d[\d,]*) posts?/i;

function findPill(doc: Document): HTMLElement | null {
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('[data-testid="pillLabel"], [role="button"]'))) {
    if (LABEL.test(el.textContent ?? "")) return el;
  }
  return null;
}

export function newItems(doc: Document): number {
  const pill = findPill(doc);
  if (!pill) return 0;
  const n = /\d[\d,]*/.exec(pill.textContent ?? "");
  return n ? Number(n[0].replace(/,/g, "")) : 1; // 件数が書かれていなければ 1 件以上あるとみなす
}

export function refresh(doc: Document): "done" | "reload" {
  const pill = findPill(doc);
  if (!pill) return "reload";
  pill.click();
  return "done";
}
