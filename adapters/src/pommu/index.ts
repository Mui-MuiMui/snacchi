import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { drawn } from "../common/drawn";
import { pageIcons } from "../common/page-icons";
import { Likes } from "../common/likes";
import { watchOpened } from "../common/opened";
import { isWriting } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { Unread } from "../common/unread";
import { handOverWheel } from "../common/wheel";
import { hookNetwork } from "./hooks";
import { likeRule } from "./likes";
import { HOST, nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";
import { Timeline } from "./timeline";

export const site: SiteId = "pommu";

// 画像の表示。/pommu/posts/<投稿 ID>/images/<何枚目>
const viewerOf = (loc: Location): string | null => /^\/pommu\/posts\/[^/]+\/images\/\d+/.exec(loc.pathname)?.[0] ?? null;
const postOf = (loc: Location): string | null =>
  viewerOf(loc) ?? /^\/pommu\/posts\/[^/]+/.exec(loc.pathname)?.[0] ?? null;

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  const timeline = new Timeline();
  const feed = (): string => win.location.pathname + (new URLSearchParams(win.location.search).get("tab") ?? "");
  const unread = new Unread(win, () => timeline.stamps(), feed); // 右クリックを止める前に置く
  const opened = watchOpened(win, postOf);
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => viewerOf(win.location) !== null);
  // Windows ではログイン画面や埋め込みの枠にもアダプタが入る。応答を読むのは、サイト自身のページだけにする
  if (win.location.hostname === HOST) hookNetwork(win, store, timeline);

  // 最初の描画に埋め込まれた投稿は API を通らないので、描画後に埋め込みのデータから読む
  let nuxtRead = false;
  const readNuxt = (): void => {
    if (nuxtRead) return;
    const text = win.document.getElementById("__NUXT_DATA__")?.textContent;
    if (!text) return;
    nuxtRead = true;
    timeline.onInitialPosts(store.ingestNuxtScript(text));
  };
  if (win.document.readyState === "loading") win.document.addEventListener("DOMContentLoaded", readNuxt);
  else readNuxt();

  const likes = new Likes(win, likeRule(win.document, store, readNuxt));
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => {
      readNuxt();
      return resolveAt(win.document, store, x, y);
    },
    textAt: (x, y) => textAt(win.document, x, y),
    nameAt: (x, y) => nameAt(win.document, x, y),
    thumbAt: (x, y) => thumbAt(win.document, x, y),
    newItems: () => {
      readNuxt();
      return unread.count();
    },
    // Pommu のタイムラインは自動更新されず、画面の操作で取り直せる箇所がない（同じタブを選び直してもキャッシュが出る）ので、再読み込みに任せる
    refresh: () => unread.refresh(opened()),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y, viewerOf(win.location) !== null),
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
    takeLiked: () => likes.take(),
  };
}

if (typeof window !== "undefined") install(window);
