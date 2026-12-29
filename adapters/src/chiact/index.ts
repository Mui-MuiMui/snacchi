import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { hookResponses } from "../common/hook-responses";
import { drawn } from "../common/drawn";
import { pageIcons } from "../common/page-icons";
import { Likes } from "../common/likes";
import { watchOpened } from "../common/opened";
import { isWriting } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { Unread } from "../common/unread";
import { handOverWheel } from "../common/wheel";
import { likeRule } from "./likes";
import { nameAt, pagePostUuid, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

export const site: SiteId = "chiact";

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  // 一覧は /api/ の JSON、画面の移動は _rsc の付いた Next.js のデータで届く
  const wants = (url: URL): boolean =>
    url.origin === win.location.origin && (url.pathname.startsWith("/api/") || url.searchParams.has("_rsc"));
  // Windows ではログイン画面や埋め込みの枠にもアダプタが入る。応答を読むのは、サイト自身のページだけにする
  if (/(^|\.)chiact\.net$/.test(win.location.hostname)) hookResponses(win, wants, (_url, text) => store.ingest(text));
  // 最初の描画に埋め込まれたデータ。ページが足していくので、増えていたら読み直す
  let embedded = 0;
  const readEmbedded = (): void => {
    const rows = (win as Window & { __next_f?: unknown }).__next_f;
    if (!Array.isArray(rows) || rows.length === embedded) return;
    embedded = rows.length;
    store.ingest(rows.map((r: unknown) => (Array.isArray(r) && typeof r[1] === "string" ? r[1] : "")).join(""));
  };
  // 投稿の番号は新しいほど大きい。おすすめ順の一覧でも、番号で新しさが分かる
  const stamps = (): number[] =>
    Array.from(win.document.querySelectorAll<HTMLElement>("article[data-post-id]"), (a) => Number(a.dataset.postId || NaN));
  const unread = new Unread(win, stamps, () => win.location.pathname); // 右クリックを止める前に置く
  const opened = watchOpened(win, pagePostUuid);
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => false);
  const likes = new Likes(win, likeRule(win.document, store, readEmbedded));
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => {
      readEmbedded();
      return resolveAt(win.document, store, x, y);
    },
    nameAt: (x, y) => nameAt(win.document, store, x, y),
    thumbAt: (x, y) => thumbAt(win.document, x, y),
    textAt: (x, y) => {
      readEmbedded();
      return textAt(win.document, store, x, y);
    },
    newItems: () => unread.count(),
    refresh: () => unread.refresh(opened()),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y, false), // 画像の表示はダイアログなので、触れた場所で分かる
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
    takeLiked: () => likes.take(),
  };
}

if (typeof window !== "undefined") install(window);
