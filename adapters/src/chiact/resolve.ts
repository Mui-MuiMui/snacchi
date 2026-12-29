import type { MediaRef, PostRef, ResolveResult } from "../protocol";
import { textOf } from "../common/post-text";
import type { PostStore } from "./store";

// 調べた Chiact の画面（2026-12-20、ゲストで確認）：
// - フィードの投稿は <article data-signed-image-post-uuid="<uuid>" data-post-id="<数値>">
// - 詳細は /posts/<uuid>。フィードから開くと /home?post=<uuid> のモーダル
// - 画像は https://cdn.private.chiact.net/posts/<postId>/media/<mediaId>/<種類>/<ハッシュ>?…署名。
//   種類は thumbnail_timeline_960 や original。署名つきで期限があり、種類を差し替えられない
// - 一覧の画像は、画面に近いものだけが読み込まれる。すべての画像は、ページが受け取ったデータから読む（store.ts）
// - 画像を大きく開いた画面は <div role="dialog" data-signed-image-post-uuid="<uuid>">
// - 画像の上に data-testid="image-save-guard-overlay" の透明画像が重なっている
// - 本文は article の section の最初の p。一覧では 1 行だけ見せ、「続きを読む」のボタンが付く
// - アカウント名（ID）は画面に出ていない（表示名だけ）。ページが受け取ったデータから読む（store.ts）。分からなければ "chiact" にする
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const MEDIA = /^\/posts\/(\d+)\/media\/(\d+)\/([^/]+)\/[^/]+$/;
const CDN = "cdn.private.chiact.net";

function postUrl(uuid: string): string {
  return `https://chiact.net/posts/${uuid}`;
}

// 今のページが指している投稿（詳細ページ、またはモーダル）
export function pagePostUuid(loc: Location): string | null {
  const m = /^\/posts\/([^/]+)\/?$/.exec(loc.pathname);
  if (m?.[1] && UUID.test(m[1])) return m[1];
  const q = new URLSearchParams(loc.search).get("post");
  return q && UUID.test(q) ? q : null;
}

function mediaOf(img: HTMLImageElement, index: number, store?: PostStore): MediaRef | null {
  let u: URL;
  try {
    u = new URL(img.getAttribute("src") ?? "");
  } catch {
    return null;
  }
  const m = u.hostname === CDN ? MEDIA.exec(u.pathname) : null;
  const mediaId = m?.[2];
  if (!m || !mediaId) return null;
  // 配信は avif。元画像の形式は画面から分からないので、アプリは拡張子を信用せず中身で決める
  return { kind: "image", index, mediaId, url: store?.original(mediaId) ?? u.href, ext: "avif" };
}

function imagesIn(root: Element): HTMLImageElement[] {
  return Array.from(root.querySelectorAll<HTMLImageElement>("img")).filter(
    (i) => i.dataset.testid !== "image-save-guard-overlay" && mediaOf(i, 0) !== null,
  );
}

export const POST = "[data-signed-image-post-uuid]";

function postOf(doc: Document, el: Element | null): { el: Element; article: HTMLElement | null; uuid: string } | null {
  if (!el) return null;
  const article = el.closest<HTMLElement>(POST);
  const uuid = article?.dataset.signedImagePostUuid ?? (el.closest("article") ? null : pagePostUuid(doc.location));
  return uuid && UUID.test(uuid) ? { el, article, uuid } : null;
}

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postOf(doc, doc.elementFromPoint(x, y));
  return at && (store.caption(at.uuid.toLowerCase()) ?? textOf(at.article?.querySelector("section p")));
}

export function nameAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postOf(doc, doc.elementFromPoint(x, y));
  return (at && store.name(at.uuid.toLowerCase())) ?? null;
}

export function thumbAt(doc: Document, x: number, y: number): string | null {
  const at = postOf(doc, doc.elementFromPoint(x, y));
  return (at && imagesIn(at.article ?? doc.body)[0]?.getAttribute("src")) ?? null;
}

export const resolveAt = (doc: Document, store: PostStore, x: number, y: number): ResolveResult =>
  resolveFrom(doc, store, doc.elementFromPoint(x, y));

export function resolveFrom(doc: Document, store: PostStore, target: Element | null): ResolveResult {
  if (!/(^|\.)chiact\.net$/.test(doc.location.hostname)) return { ok: false, reason: "unsupported_page" };
  const at = postOf(doc, target);
  if (!at) return { ok: false, reason: "no_post" };
  const { el, article, uuid } = at;

  const root = article ?? doc.body;
  const shown: MediaRef[] = [];
  let hit: number | null = null;
  for (const img of imagesIn(root)) {
    const ref = mediaOf(img, shown.length, store);
    if (!ref || shown.some((m) => m.mediaId === ref.mediaId)) continue;
    shown.push(ref);
  }
  // 画面の URL のほうが署名が新しいことがあるので、出ている画像はそちらを使う
  const all = store.images(uuid.toLowerCase());
  const media = all
    ? all.map((i, index): MediaRef => ({ kind: "image", index, mediaId: i.mediaId, url: shown.find((m) => m.mediaId === i.mediaId)?.url ?? store.original(i.mediaId) ?? i.url, ext: "avif" }))
    : shown;
  // 座標の下の画像。保護用の透明画像が上に重なるので、同じ枠の中の画像で探す
  const frame = el.closest("button, [data-testid^='post-image-viewer']");
  const under = frame ? imagesIn(frame)[0] : undefined;
  const underRef = under ? mediaOf(under, 0) : null;
  if (underRef) hit = media.find((m) => m.mediaId === underRef.mediaId)?.index ?? null;

  const account = store.account(uuid.toLowerCase()) ?? "chiact";
  const post: PostRef = { site: "chiact", postId: uuid, account, url: postUrl(uuid), media };
  return { ok: true, post, hit };
}

