import type { MediaRef, PostRef, ResolveResult } from "../protocol";
import { nameOf, textOf } from "../common/post-text";
import { imageFromUrl, type PostStore, type StoredImage } from "./store";

export const HOST = "ch.dlsite.com";

const CONTAINER = '[data-testid="post-timeline-item"], [data-testid="post-detail-view"]';
const IN_QUOTE = '[data-testid="post-quote-item"]';

// 投稿の中で、引用された投稿の中ではない要素だけを集める（引用は別の投稿のため）
function own<T extends Element>(container: Element, selector: string): T[] {
  return Array.from(container.querySelectorAll<T>(selector)).filter((e) => e.closest(IN_QUOTE) === null);
}

function accountOf(container: Element): string | null {
  const href = own<HTMLAnchorElement>(container, '[data-testid="post-username-link"]')[0]?.getAttribute("href") ?? "";
  return /^\/pommu\/profile\/(\d+)$/.exec(href)?.[1] ?? null;
}

function postIdOf(doc: Document, container: Element, account: string | null, store: PostStore): string | null {
  if (container.matches('[data-testid="post-detail-view"]')) {
    const id = /^\/pommu\/posts\/([0-9a-f]{64})\/?$/.exec(doc.location.pathname)?.[1];
    if (id) return id;
  }
  // 画像の alt は「<投稿 ID>の画像」
  for (const img of own<HTMLImageElement>(container, '[data-testid="post-image-grid-item"] img')) {
    const id = /^([0-9a-f]{64})の画像$/.exec(img.getAttribute("alt") ?? "")?.[1];
    if (id) return id;
  }
  const time = own<HTMLTimeElement>(container, "time")[0]?.getAttribute("datetime");
  return account && time ? (store.find(account, time)?.postId ?? null) : null;
}

function domImages(container: Element): StoredImage[] {
  const out: StoredImage[] = [];
  for (const img of own<HTMLImageElement>(container, '[data-testid="post-image-grid-item"] img')) {
    const i = imageFromUrl(img.getAttribute("src") ?? "");
    if (i && !out.some((o) => o.mediaId === i.mediaId)) out.push(i);
  }
  return out;
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const container = doc.elementFromPoint(x, y)?.closest(CONTAINER);
  return container ? textOf(own(container, '[data-testid="post-text-content"]')[0]) : null;
}

// リンクの中身は「<表示名>ID:<番号>」
export function nameAt(doc: Document, x: number, y: number): string | null {
  const container = doc.elementFromPoint(x, y)?.closest(CONTAINER);
  const link = container && own(container, '[data-testid="post-username-link"]')[0];
  return nameOf(link?.textContent?.replace(/\s*ID:\d+\s*$/, ""));
}

export function thumbAt(doc: Document, x: number, y: number): string | null {
  const container = doc.elementFromPoint(x, y)?.closest(CONTAINER);
  return (container && domImages(container)[0]?.url) ?? null;
}

export const resolveAt = (doc: Document, store: PostStore, x: number, y: number): ResolveResult =>
  resolveFrom(doc, store, doc.elementFromPoint(x, y));

export function resolveFrom(doc: Document, store: PostStore, el: Element | null): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const container = el?.closest(CONTAINER);
  if (!el || !container) return { ok: false, reason: "no_post" };

  const account = accountOf(container);
  const postId = postIdOf(doc, container, account, store);
  const stored = postId ? store.get(postId) : undefined;
  if (!account || !postId) return { ok: false, reason: "data_missing" };

  const images = stored && stored.images.length > 0 ? stored.images : domImages(container);
  const media = images.map((m, index): MediaRef => ({ kind: "image", index, mediaId: m.mediaId, url: m.url, ext: m.ext }));
  const post: PostRef = {
    site: "pommu",
    postId,
    account,
    url: `https://${HOST}/pommu/posts/${postId}`,
    media,
  };
  return { ok: true, post, hit: hitIndex(el, container, media) };
}

function hitIndex(el: Element, container: Element, media: MediaRef[]): number | null {
  const cell = el.closest('[data-testid="post-image-grid-item"]');
  if (!cell || !container.contains(cell) || cell.closest(IN_QUOTE)) return null;
  const id = imageFromUrl(cell.querySelector("img")?.getAttribute("src") ?? "")?.mediaId;
  return media.find((m) => m.mediaId === id)?.index ?? null;
}

