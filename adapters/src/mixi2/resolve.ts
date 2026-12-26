import type { ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { textOf } from "../common/post-text";

// 調べた mixi2 の画面（2026-12-26、ログインなしで見られる投稿のページで確認。一覧はログインが要るので見ていない）：
// - 投稿の URL は /@<ID>/posts/<uuid>
// - 投稿の中の「いいね」などのフォームに <input type="hidden" name="postId" value="<uuid>"> がある
// - 投稿者のアイコンは、/@<ID> へのリンクの中の画像
// - 画像を大きく開いたダイアログには、投稿を示すものがない
export const HOST = "mixi.social";
const UUID = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";
const POST_PATH = new RegExp(`^/@([A-Za-z0-9_-]{1,64})/posts/(${UUID})/?$`);
const AUTHOR_PATH = /^\/@([A-Za-z0-9_-]{1,64})$/;
const POST_ID = new RegExp(`^${UUID}$`);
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
function find(doc: Document, x: number, y: number): Found | "none" | "unknown" {
  let seen = false;
  for (let box = doc.elementFromPoint(x, y); box; box = box.parentElement) {
    const [id, ...more] = idsIn(box);
    if (more.length > 0) break;
    const account = id && authorOf(box, id);
    if (account) return { root: box, account, id };
    seen ||= id !== undefined;
    if (box.matches(OVERLAY)) break;
  }
  return seen ? "unknown" : "none";
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const found = find(doc, x, y);
  if (typeof found === "string") return null;
  // 触れたのが投稿の一部の箱（下のボタンの列など）のこともあるので、同じ投稿だけが入る間は外へ広げる
  let { root } = found;
  for (let box = root.parentElement; box && box !== doc.body; box = box.parentElement) {
    const ids = idsIn(box);
    if (ids.size !== 1 || !ids.has(found.id)) break;
    root = box;
  }
  return textOf(Array.from(root.querySelectorAll("p")).find((p) => !p.closest(`${LINKS}, ${OVERLAY}`)));
}

// 画像と動画は保存しないので、media はいつも空
export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const found = find(doc, x, y);
  if (found === "none") return { ok: false, reason: "no_post" };
  if (found === "unknown") return { ok: false, reason: "data_missing" };
  const { account, id } = found;
  return { ok: true, post: { site: "mixi2", postId: id, account, url: `https://${HOST}/@${account}/posts/${id}`, media: [] }, hit: null };
}
