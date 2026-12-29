import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { Bell } from "../common/bell";
import { drawn } from "../common/drawn";
import { pageIcons } from "../common/page-icons";
import { Likes } from "../common/likes";
import { lookVisible } from "../common/look-visible";
import { watchOpened } from "../common/opened";
import { isWriting } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { handOverWheel } from "../common/wheel";
import { HomeLists } from "./home-lists";
import { hookNetwork } from "./hooks";
import { likeRule } from "./likes";
import { refresh } from "./new-items";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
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
  const lists = new HomeLists(win);
  const opened = watchOpened(win, postOf);
  const bell = new Bell(win);
  const likes = new Likes(win, likeRule(win.document, store));
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => viewerOf(win.location) !== null);
  // Windows ではログイン画面や埋め込みの枠にもアダプタが入る。応答を読むのは、サイト自身のページだけにする
  if (/(^|\.)x\.com$/.test(win.location.hostname)) {
    lookVisible(win.document);
    hookNetwork(win, store, lists);
  }
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, store, x, y),
    textAt: (x, y) => textAt(win.document, store, x, y),
    nameAt: (x, y) => nameAt(win.document, store, x, y),
    thumbAt: (x, y) => thumbAt(win.document, store, x, y),
    newItems: () => bell.count(),
    refresh: () => refresh(win.document, opened(), lists.shown() !== null),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y, viewerOf(win.location) !== null),
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
    homeList: () => lists.shown(),
    takeLiked: () => likes.take(),
  };
}

if (typeof window !== "undefined") install(window);
