import type { MediaRef, PostRef, ResolveResult } from "../protocol";
import { textOf } from "../common/post-text";
import type { PostStore } from "./store";

// 調べた Chiact の画面（2026-12-20、ゲストで確認）：
// - フィードの投稿は <article data-signed-image-post-uuid="<uuid>" data-post-id="<数値>">
// - 詳細は /posts/<uuid>。フィードから開くと /home?post=<uuid> のモーダル
// - 画像は https://cdn.private.chiact.net/posts/<postId>/media/<mediaId>/<種類>/<ハッシュ>?…署名。
//   種類は thumbnail_timeline_960 や original。署名つきで期限があり、種類を差し替えられない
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

function postAt(doc: Document, x: number, y: number): { el: Element; article: HTMLElement | null; uuid: string } | null {
  const el = doc.elementFromPoint(x, y);
  if (!el) return null;
  const article = el.closest<HTMLElement>("article[data-signed-image-post-uuid]");
  const uuid = article?.dataset.signedImagePostUuid ?? (el.closest("article") ? null : pagePostUuid(doc.location));
  return uuid && UUID.test(uuid) ? { el, article, uuid } : null;
}

export function textAt(doc: Document, store: PostStore, x: number, y: number): string | null {
  const at = postAt(doc, x, y);
  return at && (store.caption(at.uuid.toLowerCase()) ?? textOf(at.article?.querySelector("section p")));
}

export function resolveAt(doc: Document, store: PostStore, x: number, y: number): ResolveResult {
  if (!/(^|\.)chiact\.net$/.test(doc.location.hostname)) return { ok: false, reason: "unsupported_page" };
  const at = postAt(doc, x, y);
  if (!at) return { ok: false, reason: "no_post" };
  const { el, article, uuid } = at;

  const root = article ?? doc.body;
  const imgs = imagesIn(root);
  const media: MediaRef[] = [];
  let hit: number | null = null;
  for (const img of imgs) {
    const ref = mediaOf(img, media.length, store);
    if (!ref || media.some((m) => m.mediaId === ref.mediaId)) continue;
    media.push(ref);
  }
  // 座標の下の画像。保護用の透明画像が上に重なるので、同じ枠の中の画像で探す
  const frame = el.closest("button, [data-testid^='post-image-viewer']");
  const under = frame ? imagesIn(frame)[0] : undefined;
  const underRef = under ? mediaOf(under, 0) : null;
  if (underRef) hit = media.find((m) => m.mediaId === underRef.mediaId)?.index ?? null;

  const account = store.account(uuid.toLowerCase()) ?? "chiact";
  const post: PostRef = { site: "chiact", postId: uuid, account, url: postUrl(uuid), media };
  return { ok: true, post, hit };
}

