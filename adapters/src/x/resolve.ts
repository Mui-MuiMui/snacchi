import type { MediaRef, PostRef, ResolveResult } from "../protocol";
import { nameOf, textOf } from "../common/post-text";
import { ACCOUNT, photoFromUrl, type PostId, type PostStore, type StoredMedia } from "./store";

function parseStatusHref(href: string | null): PostId | null {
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

// 引用された投稿は、article の中の role="link" の箱か、入れ子の article に入る。その中ではない要素か
const isOwn = (article: Element, e: Element): boolean => e.parentElement?.closest('article, [role="link"]') === article;

// article の中の投稿の status リンク。引用の中のものは後に回し、日時のリンクを優先する（引用や返信先のリンクと区別するため）
function postLinkOf(article: Element): PostId | null {
  const all = Array.from(article.querySelectorAll<HTMLAnchorElement>('a[href*="/status/"]'));
  const links = [...all.filter((l) => isOwn(article, l)), ...all.filter((l) => !isOwn(article, l))];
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
// ownOnly: 引用された投稿（div の role="link" か、入れ子の article）の画像を除く。自分の画像は a の role="link" に入っている
function imagesFromDom(article: Element, ownOnly: boolean): StoredMedia[] {
  const out: StoredMedia[] = [];
  for (const img of Array.from(article.querySelectorAll<HTMLImageElement>('[data-testid="tweetPhoto"] img'))) {
    if (ownOnly && img.closest('article, div[role="link"]') !== article) continue;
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

function postOf(store: PostStore, el: Element | null): { el: Element; article: Element; link: PostId } | null {
  let article = el?.closest("article");
  for (let outer = article; outer; outer = outer.parentElement?.closest("article")) article = outer;
  const link = article ? postLinkOf(article) : null;
  // リポストの番号なら、元の投稿に直す
  return el && article && link ? { el, article, link: store.original(link.postId) ?? link } : null;
}

const ownOf = (article: Element, selector: string): Element | undefined =>
  Array.from(article.querySelectorAll(selector)).find((e) => isOwn(article, e));

// ログイン前の画面には data-testid がない
const shownText = (article: Element): string | null =>
  textOf(ownOf(article, '[data-testid="tweetText"]') ?? ownOf(article, 'div[dir="auto"][lang]'));

// 名前、@ID、日時のリンクが、この順に並ぶ
export function nameAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postOf(store, doc.elementFromPoint(x, y));
  const name = nameOf(textOf(at && ownOf(at.article, '[data-testid="User-Name"]')?.querySelector("a")));
  return name === `@${at?.link.account}` ? null : name;
}

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postOf(store, doc.elementFromPoint(x, y));
  if (!at) return null;
  // 長い投稿は、一覧では途中までしか画面に出ない。応答には全文がある
  return store.text(at.link.postId) ?? shownText(at.article);
}

// 画面に出ている画像か、動画の表紙。アイコンやリンクのカードの画像は数えない
const THUMB = /^https:\/\/pbs\.twimg\.com\/(?:media|ext_tw_video_thumb|amplify_video_thumb|tweet_video_thumb)\//;

export function thumbAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const article = postOf(store, doc.elementFromPoint(x, y))?.article;
  for (const e of Array.from(article?.querySelectorAll("img, video") ?? [])) {
    const src = e.getAttribute(e.tagName === "VIDEO" ? "poster" : "src");
    if (src && THUMB.test(src) && e.closest('article, div[role="link"]') === article) return src;
  }
  return null;
}

export const resolveAt = (doc: Document, store: PostStore, x: number, y: number): ResolveResult =>
  resolveFrom(doc, store, doc.elementFromPoint(x, y));

export function resolveFrom(doc: Document, store: PostStore, target: Element | null, ownOnly = false): ResolveResult {
  if (!/(^|\.)x\.com$/.test(doc.location.hostname)) return { ok: false, reason: "unsupported_page" };
  const at = postOf(store, target);
  if (!at) return { ok: false, reason: "no_post" };
  const { el, article, link } = at;

  // 動画の URL を取れていなくても、投稿の URL と本文は使えるので返す
  const post = postRef(link, store.get(link.postId) ?? imagesFromDom(article, ownOnly));
  return { ok: true, post, hit: hitIndex(el, article, post.media) };
}

const postRef = (link: PostId, media: StoredMedia[]): PostRef => ({
  site: "x",
  postId: link.postId,
  account: link.account,
  url: `https://x.com/${link.account}/status/${link.postId}`,
  media: toMediaRefs(media),
});

// 画像や動画を大きく開いた画面のいいねは、article の外にある。どの投稿かは URL で決まる
export function resolveViewer(doc: Document, store: PostStore): ResolveResult {
  const link = parseStatusHref(doc.location.href);
  const media = link && store.get(link.postId);
  return link && media ? { ok: true, post: postRef(link, media), hit: null } : { ok: false, reason: "data_missing" };
}
