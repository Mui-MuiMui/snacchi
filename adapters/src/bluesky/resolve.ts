import type { MediaRef, ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { textOf } from "../common/post-text";
import { asHandle, imageFromUrl, type PostStore, type StoredMedia, type StoredPost } from "./store";

// 調べた Bluesky の画面（2026-12-26、ログイン前の画面と、公開されているソースで確認）：
// - 一覧の投稿は feedItem-by-<名前>、投稿のページの投稿は postThreadItem-by-<名前>。通知の中の投稿には印がなく、role="link" の箱だけ
// - 投稿へのリンクは日時に付く（data-tooltip がある）。投稿のページの主役の投稿にはないので、ページの URL から決める
// - 引用された投稿は、中の role="link" の箱。日時はリンクではない
// - 画像を大きく開くと、URL は変わらず、ダイアログに画像だけが出る
export const HOST = "bsky.app";
const BOX = '[data-testid^="feedItem-by-"], [data-testid^="postThreadItem-by-"], [role="link"]';
const POST_PATH = /^\/profile\/([^/]+)\/post\/([A-Za-z0-9_-]+)$/;

interface Found {
  root: Element | null; // 画像を大きく開いているときは null
  author: string; // URL に入っている、名前か DID
  rkey: string;
  post: StoredPost | undefined;
}

function parsePath(path: string | null): { author: string; rkey: string } | null {
  const m = POST_PATH.exec(path ?? "");
  return m?.[1] && m[2] ? { author: decodeURIComponent(m[1]), rkey: m[2] } : null;
}

function linkOf(box: Element): { author: string; rkey: string } | null {
  if (box.matches('[data-testid^="postThreadItem-by-"]:not([role="link"])')) return parsePath(box.ownerDocument.location.pathname);
  for (const a of Array.from(box.querySelectorAll("a[data-tooltip]"))) {
    const link = parsePath(a.getAttribute("href"));
    if (link) return link;
  }
  return null;
}

const imageUnder = (el: Element): StoredMedia | null =>
  imageFromUrl((el.closest("img") ?? el.closest("button")?.querySelector("img"))?.getAttribute("src"));

function find(store: PostStore, el: Element): Found | null {
  if (el.closest(OVERLAY)) {
    const id = imageUnder(el)?.mediaId;
    const post = id ? store.withMedia(id) : undefined;
    return post ? { root: null, author: post.handle ?? post.did, rkey: post.rkey, post } : null;
  }
  for (let box = el.closest(BOX); box; box = box.parentElement?.closest(BOX) ?? null) {
    const link = linkOf(box);
    if (link) return { root: box, ...link, post: store.get(link.author, link.rkey) };
  }
  return null;
}

// 引用された投稿と、リンクのカードの中ではない要素だけ
const own = <T extends Element>(root: Element, selector: string): T[] =>
  Array.from(root.querySelectorAll<T>(selector)).filter((e) => (e.parentElement?.closest('[role="link"]') ?? root).contains(root));

function shownImages(root: Element): StoredMedia[] {
  const all = own<HTMLImageElement>(root, "img").flatMap((i) => imageFromUrl(i.getAttribute("src")) ?? []);
  return all.filter((m, i) => all.findIndex((o) => o.mediaId === m.mediaId) === i);
}

const postOf = (store: PostStore, el: Element | null): (Found & { el: Element }) | null => {
  const found = el && find(store, el);
  return found && { ...found, el };
};

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const found = postOf(store, doc.elementFromPoint(x, y));
  if (!found) return null;
  if (found.post) return found.post.text || null;
  return found.root && textOf(own(found.root, '[data-testid="postText"], [data-word-wrap]')[0]);
}

export const nameAt = (doc: Document, store: PostStore, x: number, y: number): string | null =>
  postOf(store, doc.elementFromPoint(x, y))?.post?.name ?? null;

// 動画の表紙は、動画の後ろの箱の背景にある
const VIDEO_THUMB = /https:\/\/video\.bsky\.app\/watch\/[^"')\s]+/;

export function thumbAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const found = postOf(store, doc.elementFromPoint(x, y));
  if (!found) return null;
  if (!found.root) return imageUnder(found.el)?.url ?? null;
  for (const e of own(found.root, 'img, [style*="video.bsky.app"]')) {
    const src = e.getAttribute("src");
    const thumb = src ? imageFromUrl(src) && src : VIDEO_THUMB.exec(e.getAttribute("style") ?? "")?.[0];
    if (thumb) return thumb;
  }
  return null;
}

export const resolveAt = (doc: Document, store: PostStore, x: number, y: number): ResolveResult =>
  resolveFrom(doc, store, doc.elementFromPoint(x, y));

export function resolveFrom(doc: Document, store: PostStore, target: Element | null): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const found = postOf(store, target);
  if (!found) return { ok: false, reason: "no_post" };
  const { el, root, author, rkey, post } = found;
  const name = post?.handle ?? asHandle(author) ?? author;
  const media = (post?.media ?? (root ? shownImages(root) : [])).map((m, index): MediaRef =>
    m.kind === "video" ? { kind: "video", index, mediaId: m.mediaId, url: m.url, ext: "mp4" } : { kind: "image", index, mediaId: m.mediaId, url: m.url, ext: m.ext, ...(m.fallbackUrl ? { fallbackUrl: m.fallbackUrl } : {}) },
  );
  const id = imageUnder(el)?.mediaId;
  return {
    ok: true,
    post: { site: "bluesky", postId: rkey, account: name.replaceAll(":", "_"), url: `https://${HOST}/profile/${name}/post/${rkey}`, media },
    hit: media.find((m) => m.mediaId === id)?.index ?? null,
  };
}
