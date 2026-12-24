import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { drawn } from "../common/drawn";
import { watchOpened } from "../common/opened";
import { isWriting } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { Unread } from "../common/unread";
import { handOverWheel } from "../common/wheel";
import { hookNetwork } from "./hooks";
import { findPill, newItems, stamps } from "./new-items";
import { resolveAt } from "./resolve";
import { PostStore } from "./store";

export const site: SiteId = "x";

// 画像・動画の表示。投稿の /<ID>/status/<番号>/photo/<何枚目> と、プロフィールの /<ID>/photo、/<ID>/header_photo
const viewerOf = (loc: Location): string | null =>
  /^\/[^/]+\/(?:status\/\d+\/(?:photo|video)\/\d+|(?:header_)?photo(?=\/|$))/.exec(loc.pathname)?.[0] ?? null;
const postOf = (loc: Location): string | null =>
  viewerOf(loc) ?? /^\/[^/]+\/status\/\d+/.exec(loc.pathname)?.[0] ?? null;

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  const unread = new Unread(win, () => stamps(win.document), () => win.location.pathname); // 右クリックを止める前に置く
  const opened = watchOpened(win, postOf);
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => viewerOf(win.location) !== null);
  hookNetwork(win, store);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, store, x, y),
    // 自動更新で一覧に出た分と、まだ一覧に出ていない分（X が部品で知らせる）
    newItems: () => {
      const listed = unread.count();
      const waiting = newItems(win.document);
      return listed === null && waiting === 0 ? null : (listed ?? 0) + waiting;
    },
    refresh: () => unread.refresh(opened(), findPill(win.document)),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y, viewerOf(win.location) !== null),
    columnsMoving,
    drawn: () => drawn(win),
  };
}

if (typeof window !== "undefined") install(window);
