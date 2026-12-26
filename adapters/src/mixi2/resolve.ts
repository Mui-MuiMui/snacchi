import type { MediaRef, ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { textOf } from "../common/post-text";

// 調べた mixi2 の画面（2026-12-26、ログインなしで見られる投稿のページで確認。一覧はログインが要るので見ていない）：
// - 投稿の URL は /@<ID>/posts/<uuid>
// - 投稿の中の「いいね」などのフォームに <input type="hidden" name="postId" value="<uuid>"> がある
// - 投稿者のアイコンは、/@<ID> へのリンクの中の画像
// - 画像は https://media.mixi.social/images/<uuid>/<大きさ>/<uuid>。一覧は s、大きく開くと l。どちらも WebP
// - 大きく開いた画像はダイアログに出る。中に投稿を示すものはなく、後ろの投稿に同じ画像がある
export const HOST = "mixi.social";
const UUID = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
const POST_PATH = new RegExp(`^/@([A-Za-z0-9_-]{1,64})/posts/(${UUID})/?$`);
const AUTHOR_PATH = /^\/@([A-Za-z0-9_-]{1,64})$/;
const POST_ID = new RegExp(`^${UUID}$`);
const IMAGE = new RegExp(`^(https://media\\.mixi\\.social/images/${UUID})/[a-z]+/(${UUID})$`);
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

function imageOf(img: Element): { mediaId: string; url: string } | null {
  const m = IMAGE.exec(img.getAttribute("src") ?? "");
  return m?.[1] && m[2] ? { mediaId: m[2], url: `${m[1]}/l/${m[2]}` } : null;
}

const imagesIn = (box: Element): Element[] => Array.from(box.querySelectorAll("img")).filter((i) => imageOf(i) !== null);

// 引用された投稿の中ではないか
function isOwn(e: Element, root: Element, id: string): boolean {
  if (e.closest(OVERLAY) || e.closest(LINKS)) return false;
  for (let box = e.parentElement; box && box !== root; box = box.parentElement) {
    const ids = idsIn(box);
    if (ids.size > 0 && !ids.has(id)) return false;
  }
  return true;
}

// 触れた場所の画像。画像に別の箱が重なっていることもあるので、画像が 1 枚だけ入る箱まで外へたどる
function imageUnder(el: Element): Element | null {
  const viewer = el.closest(OVERLAY);
  if (viewer) {
    const shown = imagesIn(viewer).filter((i) => !i.closest('[aria-hidden="true"]'));
    return shown.length === 1 ? shown[0]! : null;
  }
  if (imageOf(el)) return el;
  for (let box: Element | null = el; box; box = box.parentElement) {
    const found = imagesIn(box);
    if (found.length > 0) return found.length === 1 ? found[0]! : null;
  }
  return null;
}

// 触れた場所と、その画像。大きく開いた画像の上なら、後ろの投稿の同じ画像に置き換える
function touched(doc: Document, x: number, y: number): { el: Element | null; mediaId: string | undefined } {
  const el = doc.elementFromPoint(x, y);
  const img = el && imageUnder(el);
  const mediaId = (img && imageOf(img)?.mediaId) ?? undefined;
  if (!el?.closest(OVERLAY)) return { el, mediaId };
  const behind = mediaId ? imagesIn(doc.body).find((i) => !i.closest(OVERLAY) && imageOf(i)?.mediaId === mediaId) : undefined;
  return { el: behind ?? el, mediaId };
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const found = find(touched(doc, x, y).el);
  if (typeof found === "string") return null;
  const root = wholeOf(found);
  return textOf(Array.from(root.querySelectorAll("p")).find((p) => !p.closest(`${LINKS}, ${OVERLAY}`)));
}

// 動画は保存しないので、media は画像だけ
export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const { el, mediaId } = touched(doc, x, y);
  const found = find(el);
  if (found === "none") return { ok: false, reason: "no_post" };
  if (found === "unknown") return { ok: false, reason: "data_missing" };
  const { account, id } = found;
  const root = wholeOf(found);
  const media: MediaRef[] = [];
  for (const img of imagesIn(root).filter((i) => isOwn(i, root, id))) {
    const image = imageOf(img)!;
    if (!media.some((m) => m.mediaId === image.mediaId)) media.push({ kind: "image", index: media.length, ...image, ext: "webp" });
  }
  const hit = media.find((m) => m.mediaId === mediaId)?.index ?? null;
  return { ok: true, post: { site: "mixi2", postId: id, account, url: `https://${HOST}/@${account}/posts/${id}`, media }, hit };
}
