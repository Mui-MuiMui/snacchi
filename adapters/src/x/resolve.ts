import type { MediaRef, PostRef, ResolveResult } from "../protocol";
import { textOf } from "../common/post-text";
import { photoFromUrl, type PostStore, type StoredMedia } from "./store";

const ACCOUNT = /^[A-Za-z0-9_]{1,50}$/;

interface Link { postId: string; account: string }

function parseStatusHref(href: string | null): Link | null {
  if (!href) return null;
  let path: string;
  try {
    path = new URL(href, "https://x.com").pathname;
  } catch {
    return null;
  }
  const m = /^\/([^/]+)\/status\/(\d+)(?:\/|$)/.exec(path);
  const account = m?.[1];
  const postId = m?.[2];
  return account && postId && ACCOUNT.test(account) ? { account, postId } : null;
}

// article の中の投稿の status リンク。日時のリンクを優先する（引用や返信先のリンクと区別するため）
function postLinkOf(article: Element): Link | null {
  const links = Array.from(article.querySelectorAll<HTMLAnchorElement>('a[href*="/status/"]'));
  for (const a of links.filter((l) => l.querySelector("time"))) {
    const link = parseStatusHref(a.getAttribute("href"));
    if (link) return link;
  }
  for (const a of links) {
    const link = parseStatusHref(a.getAttribute("href"));
    if (link) return link;
  }
  return null;
}

// 応答を取り込めていないときの代わりに、画面に出ている画像から作る
function imagesFromDom(article: Element): StoredMedia[] {
  const out: StoredMedia[] = [];
  for (const img of Array.from(article.querySelectorAll<HTMLImageElement>('[data-testid="tweetPhoto"] img'))) {
    const p = photoFromUrl(img.getAttribute("src") ?? "");
    if (p && !out.some((o) => o.kind === "image" && o.mediaId === p.mediaId)) out.push(p);
  }
  return out;
}

function toMediaRefs(list: StoredMedia[]): MediaRef[] {
  return list.map((m, index): MediaRef =>
    m.kind === "video"
      ? { kind: "video", index, mediaId: m.mediaId, url: m.url, ext: "mp4" }
      : { kind: "image", index, mediaId: m.mediaId, url: m.url, ext: m.ext },
  );
}

// 座標の下にあったメディアの index。見つからなければ null
function hitIndex(el: Element, article: Element, media: MediaRef[]): number | null {
  if (el.closest('video, [data-testid="videoPlayer"]')) {
    return media.find((m) => m.kind === "video")?.index ?? null;
  }
  const photo = el.closest('[data-testid="tweetPhoto"]');
  if (!photo || !article.contains(photo)) return null;
  const src = photo.querySelector("img")?.getAttribute("src") ?? "";
  const id = photoFromUrl(src)?.mediaId;
  return media.find((m) => m.kind === "image" && m.mediaId === id)?.index ?? null;
}

function postAt(doc: Document, x: number, y: number): { el: Element; article: Element; link: Link } | null {
  const el = doc.elementFromPoint(x, y);
  const article = el?.closest("article");
  const link = article ? postLinkOf(article) : null;
  return el && article && link ? { el, article, link } : null;
}

// 引用された投稿は、article の中の role="link" の箱か、入れ子の article に入る。ログイン前の画面には data-testid がない
function shownText(article: Element): string | null {
  const own = (selector: string): Element | undefined =>
    Array.from(article.querySelectorAll(selector)).find((e) => e.parentElement?.closest('article, [role="link"]') === article);
  return textOf(own('[data-testid="tweetText"]') ?? own('div[dir="auto"][lang]'));
}

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postAt(doc, x, y);
  if (!at) return null;
  // 長い投稿は、一覧では途中までしか画面に出ない。応答には全文がある
  return store.text(at.link.postId) ?? shownText(at.article);
}

export function resolveAt(doc: Document, store: PostStore, x: number, y: number): ResolveResult {
  if (!/(^|\.)x\.com$/.test(doc.location.hostname)) return { ok: false, reason: "unsupported_page" };
  const at = postAt(doc, x, y);
  if (!at) return { ok: false, reason: "no_post" };
  const { el, article, link } = at;

  const stored = store.get(link.postId) ?? imagesFromDom(article);
  // 動画の要素があるのに URL を取れていないときは、取れなかったと伝える（投稿 URL だけを返さない）
  const hasVideo = article.querySelector("video") !== null;
  if (hasVideo && !stored.some((m) => m.kind === "video")) return { ok: false, reason: "data_missing" };

  const media = toMediaRefs(stored);
  const post: PostRef = {
    site: "x",
    postId: link.postId,
    account: link.account,
    url: `https://x.com/${link.account}/status/${link.postId}`,
    media,
  };
  return { ok: true, post, hit: hitIndex(el, article, media) };
}
