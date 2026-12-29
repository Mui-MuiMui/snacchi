import type { MediaRef, ResolveResult } from "../protocol";
import { textOf } from "../common/post-text";
import { fileOf, USERNAME, type PostStore, type StoredMedia, type StoredPost } from "./store";

// 調べた Threads の画面（2026-12-29、ログインなしで見られるプロフィールと投稿のページで確認。ホームはログインが要るので見ていない）：
// - 投稿は data-pressable-container の付いた箱。中の、日時の付いたリンクが /@<ID>/post/<コード>
// - 画像は picture の中の img で、/@<ID>/post/<コード>/media へのリンクが付く。動画は video の src が mp4 そのもの
// - 画像を大きく開くと、URL が /@<ID>/post/<コード>/media になり、role="dialog" の箱に画像だけが出る
// - 最初に出る投稿のデータは、<script type="application/json"> に書き込まれている
export const HOST = "www.threads.com";
export const BOX = "[data-pressable-container]";
const POST_PATH = /^\/@([^/]+)\/post\/([A-Za-z0-9_-]{1,64})(?:\/media)?\/?$/;

interface Link {
  username: string;
  code: string;
}

function parsePath(path: string): Link | null {
  const m = POST_PATH.exec(path);
  return m?.[1] && m[2] && USERNAME.test(m[1]) ? { username: m[1], code: m[2] } : null;
}

export const pagePost = (loc: Location): string | null => parsePath(loc.pathname)?.code ?? null;

// 引用された投稿など、中にある別の箱のものは除く
export const ownIn = (box: Element, selector: string): Element[] =>
  Array.from(box.querySelectorAll(selector)).filter((e) => e.parentElement?.closest(BOX) === box);

function timeLink(box: Element): (Link & { a: Element }) | null {
  for (const time of ownIn(box, "a time")) {
    const a = time.closest("a")!;
    const link = parsePath((a.getAttribute("href") ?? "").replace(/^https:\/\/[^/]+/, "").replace(/[?#].*$/, ""));
    if (link) return { ...link, a };
  }
  return null;
}

interface Found extends Link {
  el: Element;
  root: Element;
  time: Element | null;
  post: StoredPost | undefined;
}

const read = new WeakSet<Element>();

function readPage(doc: Document, store: PostStore): void {
  for (const s of Array.from(doc.querySelectorAll('script[type="application/json"]'))) {
    if (read.has(s)) continue;
    read.add(s);
    if (s.textContent?.includes('"image_versions2"')) store.ingest(s.textContent);
  }
}

function find(doc: Document, store: PostStore, el: Element | null): Found | null {
  if (doc.location.hostname !== HOST) return null;
  readPage(doc, store);
  for (let box = el?.closest(BOX) ?? null; el && box; box = box.parentElement?.closest(BOX) ?? null) {
    const link = timeLink(box);
    if (link) return { el, root: box, username: link.username, code: link.code, time: link.a, post: store.get(link.code) };
    const page = box.matches('[role="dialog"]') ? parsePath(doc.location.pathname) : null;
    if (page) return { el, root: box, ...page, time: null, post: store.get(page.code) };
  }
  return null;
}

// 画面に出ている投稿の画像と動画。アイコンや、リンクのカードの画像は picture に入っていない
const shown = (found: Found): Element[] => ownIn(found.root, found.time ? "picture img, video" : "img, video");

function mediaIn(found: Found): StoredMedia[] {
  if (found.post) return found.post.media;
  const all = shown(found).flatMap((e): StoredMedia[] => {
    const file = fileOf(e.getAttribute("src"));
    if (!file) return [];
    const kind = file.ext === "mp4" ? "video" : "image";
    return [{ kind, mediaId: file.id.slice(0, 128), url: file.url, thumb: file.url, ext: file.ext }];
  });
  return all.filter((m, i) => all.findIndex((o) => o.mediaId === m.mediaId) === i);
}

// 触れた画像か動画。動画には再生ボタンなどが重なっているので、動画の隣にある箱の上も動画とみなす
function hitOf(found: Found, media: StoredMedia[]): number | null {
  const { el, root } = found;
  const image = el.closest("img") ?? el.closest("a, picture")?.querySelector("picture img");
  const id = fileOf(image?.getAttribute("src"))?.id;
  const byImage = id ? media.findIndex((m) => m.mediaId === id.slice(0, 128)) : -1;
  if (byImage >= 0) return byImage;
  const movies = shown(found).filter((e) => e.matches("video"));
  const player = el.closest("video, [data-instancekey]");
  if (!player || !root.contains(player)) return null;
  const nth = movies.findIndex((v) => v === player || v.parentElement?.contains(player));
  const index = media.flatMap((m, i) => (m.kind === "video" ? [i] : []))[nth];
  return index ?? null;
}

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const found = find(doc, store, doc.elementFromPoint(x, y));
  if (!found) return null;
  if (found.post) return found.post.text || null;
  const { time, root } = found;
  const body = time && ownIn(root, 'span[dir="auto"]').find((s) => !s.contains(time) && !s.closest('a, [role="button"]') && time.compareDocumentPosition(s) & Node.DOCUMENT_POSITION_FOLLOWING);
  if (!body) return null;
  const copy = body.cloneNode(true) as Element;
  for (const b of Array.from(copy.querySelectorAll('[role="button"]'))) b.remove(); // 「翻訳」など
  return textOf(copy);
}

export const nameAt = (doc: Document, store: PostStore, x: number, y: number): string | null =>
  find(doc, store, doc.elementFromPoint(x, y))?.post?.name ?? null;

export function thumbAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const found = find(doc, store, doc.elementFromPoint(x, y));
  const first = found && mediaIn(found)[0];
  return first && fileOf(first.thumb)?.ext !== "mp4" ? first.thumb : null;
}

export const resolveAt = (doc: Document, store: PostStore, x: number, y: number): ResolveResult => resolveFrom(doc, store, doc.elementFromPoint(x, y));

export function resolveFrom(doc: Document, store: PostStore, target: Element | null): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const found = find(doc, store, target);
  if (!found) return { ok: false, reason: "no_post" };
  const stored = mediaIn(found);
  const media = stored.map(({ kind, mediaId, url, ext }, index): MediaRef => (kind === "video" ? { kind, index, mediaId, url, ext: "mp4" } : { kind, index, mediaId, url, ext }));
  const { username, code } = found;
  return { ok: true, post: { site: "threads", postId: code, account: username, url: `https://${HOST}/@${username}/post/${code}`, media }, hit: hitOf(found, stored) };
}
