import { isShown, refreshPage } from "../common/refresh";
import type { RefreshResult } from "../protocol";

// 新着の部品。ゲストの画面には出ないので、文言は推測。ログインして確かめる（#9 のコメント）
const LABEL = /新着|新しい(作品|投稿)/;

function findPill(doc: Document): HTMLElement | null {
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('button, [role="button"]'))) {
    if (LABEL.test(el.textContent ?? "") && (el.textContent ?? "").length < 30 && isShown(el)) return el;
  }
  return null;
}

export function newItems(doc: Document): number {
  const pill = findPill(doc);
  if (!pill) return 0;
  const n = /\d[\d,]*/.exec(pill.textContent ?? "");
  return n ? Number(n[0].replace(/,/g, "")) : 1;
}

export function refresh(doc: Document): RefreshResult {
  return refreshPage(doc, findPill(doc));
}
