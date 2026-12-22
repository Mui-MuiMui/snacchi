import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { takeBackRightClick } from "../common/take-back-right-click";
import { Unread } from "../common/unread";
import { resolveAt } from "./resolve";

export const site: SiteId = "chiact";

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  // 投稿の番号は新しいほど大きい。おすすめ順の一覧でも、番号で新しさが分かる
  const stamps = (): number[] =>
    Array.from(win.document.querySelectorAll<HTMLElement>("article[data-post-id]"), (a) => Number(a.dataset.postId || NaN));
  const unread = new Unread(win, stamps, () => win.location.pathname); // 右クリックを止める前に置く
  takeBackRightClick(win);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, x, y),
    newItems: () => unread.count(),
    refresh: () => unread.refresh(),
  };
}

if (typeof window !== "undefined") install(window);
