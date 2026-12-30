import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { Bell } from "../common/bell";
import { drawn } from "../common/drawn";
import { pageIcons } from "../common/page-icons";
import { hookResponses } from "../common/hook-responses";
import { Likes } from "../common/likes";
import { lookVisible } from "../common/look-visible";
import { watchOpened } from "../common/opened";
import { isWriting, refreshPage } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { handOverWheel } from "../common/wheel";
import { likeRule } from "./likes";
import { HOST, nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

export const site: SiteId = "bluesky";

const postOf = (loc: Location): string | null => /^\/profile\/[^/]+\/post\/[^/]+/.exec(loc.pathname)?.[0] ?? null;

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  const opened = watchOpened(win, postOf);
  const bell = new Bell(win);
  const likes = new Likes(win, likeRule(win.document, store));
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => false); // 画像の表示はダイアログなので、画面を覆うもので分かる
  // Windows では埋め込みの枠にもアダプタが入る。応答を読むのは、サイト自身のページだけにする
  if (win.location.hostname === HOST) {
    lookVisible(win.document);
    // API のホストは、アカウントの置き場所ごとに違う
    hookResponses(win, (url) => url.pathname.startsWith("/xrpc/app.bsky."), (_url, text) => store.ingest(text));
  }
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, store, x, y),
    textAt: (x, y) => textAt(win.document, store, x, y),
    nameAt: (x, y) => nameAt(win.document, store, x, y),
    thumbAt: (x, y) => thumbAt(win.document, store, x, y),
    newItems: () => bell.count(),
    refresh: () => refreshPage(win.document, opened()),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y, false),
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
    takeLiked: () => likes.take(),
  };
}

if (typeof window !== "undefined") install(window);
