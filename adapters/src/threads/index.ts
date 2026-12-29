import { Bell } from "../common/bell";
import { hookResponses } from "../common/hook-responses";
import { Likes } from "../common/likes";
import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { likeRule } from "./likes";
import { HOST, nameAt, pagePost, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

export const site: SiteId = "threads";

const API = /^\/(?:api\/graphql|graphql\/query)\/?$/;

export function install(win: Window & typeof globalThis): void {
  if ((win as { __snacchi?: unknown }).__snacchi) return;
  const store = new PostStore();
  if (win.location.hostname === HOST) {
    hookResponses(win, (url) => url.hostname === HOST && API.test(url.pathname), (_url, text) => store.ingest(text));
  }
  installUnseen(win, {
    site,
    pagePost,
    resolveAt: (doc, x, y) => resolveAt(doc, store, x, y),
    textAt: (doc, x, y) => textAt(doc, store, x, y),
    nameAt: (doc, x, y) => nameAt(doc, store, x, y),
    thumbAt: (doc, x, y) => thumbAt(doc, store, x, y),
    // 画面のバッジの形は、ログインしないと分からない。サイト自身が、開いている間ときどき取りに行く数を使う
    bell: new Bell(win, () => store.unread, /^\/activity(\/|$)/),
    likes: new Likes(win, likeRule(win.document, store)),
  });
}

if (typeof window !== "undefined") install(window);
