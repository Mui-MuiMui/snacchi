import type { MediaRef, ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { nameOf, textOf } from "../common/post-text";

// 調べた mixi2 の画面（2026-12-26、ログインなしで見られる投稿のページで確認。一覧はログインが要るので見ていない）：
// - 投稿の URL は /@<ID>/posts/<uuid>
// - 投稿の中の「いいね」などのフォームに <input type="hidden" name="postId" value="<uuid>"> がある
// - 投稿者のアイコンは、/@<ID> へのリンクの中の画像
// - 画像は https://media.mixi.social/images/<uuid>/<大きさ>/<uuid>。一覧は s、大きく開くと l。どちらも WebP
// - 動画は video の poster が https://media.mixi.social/videos/<uuid>/v/<uuid>/preview、src が同じ場所の playlist.m3u8（HLS）
// - 大きく開いた画像はダイアログに出る。中に投稿を示すものはなく、後ろの投稿に同じ画像がある
export const HOST = "mixi.social";
const UUID = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
const POST_PATH = new RegExp(`^/@([A-Za-z0-9_-]{1,64})/posts/(${UUID})/?$`);
const AUTHOR_PATH = /^\/@([A-Za-z0-9_-]{1,64})$/;
const POST_ID = new RegExp(`^${UUID}$`);
const IMAGE = new RegExp(`^(https://media\\.mixi\\.social/images/${UUID})/[a-z]+/(${UUID})$`);
const VIDEO = new RegExp(`^(https://media\\.mixi\\.social/videos/${UUID}/v/(${UUID}))/(?:preview|playlist\\.m3u8)$`);
const LINKS = 'a[href*="/posts/"]';

interface Found {
  root: Element;
  account: string;
  id: string;
}

const parsePath = (path: string | null): { account: string; id: string } | null => {
  const m = POST_PATH.exec(path ?? "");
  return m?.[1] && m[2] ? { account: m[1], id: m[2] } : null;
};

export const pagePost = (loc: Location): string | null => parsePath(loc.pathname)?.id ?? null;

// その箱の中にある投稿の ID。フォームになければリンクから
function idsIn(box: Element): Set<string> {
  const ids = Array.from(box.querySelectorAll<HTMLInputElement>('input[name="postId"]'), (i) => i.value).filter((v) => POST_ID.test(v));
  if (ids.length > 0) return new Set(ids);
  return new Set(Array.from(box.querySelectorAll(LINKS)).flatMap((a) => parsePath(a.getAttribute("href"))?.id ?? []));
}

function authorOf(box: Element, id: string): string | null {
  const page = parsePath(box.ownerDocument.location.pathname);
  if (page?.id === id) return page.account;
  for (const a of Array.from(box.querySelectorAll(LINKS))) {
    const link = parsePath(a.getAttribute("href"));
    if (link?.id === id) return link.account;
  }
  // リポストした人のリンクと区別するため、アイコンの付いたものを使う
  for (const a of Array.from(box.querySelectorAll('a[href^="/@"]'))) {
    const account = a.querySelector("img") && AUTHOR_PATH.exec(a.getAttribute("href") ?? "")?.[1];
    if (account) return account;
  }
  return null;
}

// 触れた場所から外へたどり、投稿の ID と投稿者がそろった箱。2 つ以上の投稿が入る箱まで来たら、投稿の外
function find(el: Element | null): Found | "none" | "unknown" {
  let seen = false;
  for (let box = el; box; box = box.parentElement) {
    const [id, ...more] = idsIn(box);
    if (more.length > 0) break;
    const account = id && authorOf(box, id);
    if (account) return { root: box, account, id };
    seen ||= id !== undefined;
    if (box.matches(OVERLAY)) break;
  }
  return seen ? "unknown" : "none";
}

// 触れたのが投稿の一部の箱（下のボタンの列など）のこともあるので、同じ投稿だけが入る間は外へ広げる
function wholeOf({ root, id }: Found): Element {
  for (let box = root.parentElement; box && box !== root.ownerDocument.body; box = box.parentElement) {
    const ids = idsIn(box);
    if (ids.size !== 1 || !ids.has(id)) break;
    root = box;
  }
  return root;
}

type Media = { kind: "image"; mediaId: string; url: string; ext: "webp" } | { kind: "video"; mediaId: string; url: string; ext: "mp4" };

// 動画はプレイリストを渡し、アプリが 1 本の mp4 にする
function mediaOf(e: Element): Media | null {
  for (const src of [e.getAttribute("src"), e.getAttribute("poster")]) {
    const image = IMAGE.exec(src ?? "");
    if (image?.[1] && image[2]) return { kind: "image", mediaId: image[2], url: `${image[1]}/l/${image[2]}`, ext: "webp" };
    const video = VIDEO.exec(src ?? "");
    if (video?.[1] && video[2]) return { kind: "video", mediaId: video[2], url: `${video[1]}/playlist.m3u8`, ext: "mp4" };
  }
  return null;
}

const mediaIn = (box: Element): Element[] => Array.from(box.querySelectorAll("img, video")).filter((e) => mediaOf(e) !== null);

// 同じ動画の、再生前の画像と video が並ぶこともあるので、ID で数える
const onlyOne = (list: Element[]): Element | null => (new Set(list.map((e) => mediaOf(e)?.mediaId)).size === 1 ? list[0]! : null);

// 引用された投稿の中ではないか
function isOwn(e: Element, root: Element, id: string): boolean {
  if (e.closest(OVERLAY) || e.closest(LINKS)) return false;
  for (let box = e.parentElement; box && box !== root; box = box.parentElement) {
    const ids = idsIn(box);
    if (ids.size > 0 && !ids.has(id)) return false;
  }
  return true;
}

// 触れた場所の画像か動画。別の箱が重なっていることもあるので、1 つだけ入る箱まで外へたどる
function mediaUnder(el: Element): Element | null {
  const viewer = el.closest(OVERLAY);
  if (viewer) return onlyOne(mediaIn(viewer).filter((i) => !i.closest('[aria-hidden="true"]')));
  if (mediaOf(el)) return el;
  for (let box: Element | null = el; box; box = box.parentElement) {
    const found = mediaIn(box);
    if (found.length > 0) return onlyOne(found);
  }
  return null;
}

// 触れた場所と、その画像か動画。大きく開いた画像の上なら、後ろの投稿の同じ画像に置き換える
function touched(doc: Document, x: number, y: number): { el: Element | null; mediaId: string | undefined } {
  const el = doc.elementFromPoint(x, y);
  const media = el && mediaUnder(el);
  const mediaId = (media && mediaOf(media)?.mediaId) ?? undefined;
  if (!el?.closest(OVERLAY)) return { el, mediaId };
  const behind = mediaId ? mediaIn(doc.body).find((i) => !i.closest(OVERLAY) && mediaOf(i)?.mediaId === mediaId) : undefined;
  return { el: behind ?? el, mediaId };
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const found = find(touched(doc, x, y).el);
  if (typeof found === "string") return null;
  const root = wholeOf(found);
  return textOf(Array.from(root.querySelectorAll("p")).find((p) => !p.closest(`${LINKS}, ${OVERLAY}`)));
}

// 投稿者へのリンクは、アイコン、表示名、@ID に付く
export function nameAt(doc: Document, x: number, y: number): string | null {
  const found = find(touched(doc, x, y).el);
  if (typeof found === "string") return null;
  const links = Array.from(wholeOf(found).querySelectorAll(`a[href="/@${found.account}"]`));
  for (const a of links) {
    const name = nameOf(a.textContent?.trim().replace(new RegExp(`@${found.account}$`), ""));
    if (name) return name;
  }
  return null;
}

export function thumbAt(doc: Document, x: number, y: number): string | null {
  const found = find(touched(doc, x, y).el);
  if (typeof found === "string") return null;
  const root = wholeOf(found);
  const first = mediaIn(root).find((e) => isOwn(e, root, found.id));
  // 動画の src はプレイリストなので、表紙のほうを使う
  return first?.getAttribute(first.tagName === "VIDEO" ? "poster" : "src") ?? null;
}

export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const { el, mediaId } = touched(doc, x, y);
  const found = find(el);
  if (found === "none") return { ok: false, reason: "no_post" };
  if (found === "unknown") return { ok: false, reason: "data_missing" };
  const { account, id } = found;
  const root = wholeOf(found);
  const media: MediaRef[] = [];
  for (const e of mediaIn(root).filter((i) => isOwn(i, root, id))) {
    const found = mediaOf(e)!;
    if (!media.some((m) => m.mediaId === found.mediaId)) media.push({ index: media.length, ...found });
  }
  const hit = media.find((m) => m.mediaId === mediaId)?.index ?? null;
  return { ok: true, post: { site: "mixi2", postId: id, account, url: `https://${HOST}/@${account}/posts/${id}`, media }, hit };
}
