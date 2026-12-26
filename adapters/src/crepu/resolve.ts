import type { ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";

// くるっぷの画面の作りは確かめていない。
// 使うのは、公開で共有されている投稿の URL の形（https://crepu.net/post/<数字>）だけ。
// 投稿者、本文、画像の場所は分からないので読まない
export const HOST = "crepu.net";
const POST_PATH = /^\/post\/(\d{1,20})(?:\/|$)/;

const idOf = (path: string): string | null => POST_PATH.exec(path)?.[1] ?? null;

export const pagePost = (loc: Location): string | null => idOf(loc.pathname);

function idsIn(box: Element): Set<string> {
  const links = [...(box.matches("a[href]") ? [box] : []), ...Array.from(box.querySelectorAll('a[href*="/post/"]'))];
  return new Set(
    links.flatMap((a) => {
      const { hostname, pathname } = a as HTMLAnchorElement;
      return (hostname === HOST && idOf(pathname)) || [];
    }),
  );
}

// 触れた場所から外へたどり、投稿へのリンクが初めて見つかった箱。2 つ以上の投稿が入る箱なら、投稿の外。
// リンクがなければ、いま開いている投稿のページ
function find(doc: Document, x: number, y: number): string | null {
  for (let box = doc.elementFromPoint(x, y); box; box = box.parentElement) {
    const [id, ...more] = idsIn(box);
    if (id) return more.length === 0 ? id : pagePost(doc.location);
    if (box.matches(OVERLAY)) break;
  }
  return pagePost(doc.location);
}

export const textAt = (): string | null => null;

export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const id = find(doc, x, y);
  if (!id) return { ok: false, reason: "no_post" };
  return { ok: true, post: { site: "crepu", postId: id, account: "crepu", url: `https://${HOST}/post/${id}`, media: [] }, hit: null };
}
