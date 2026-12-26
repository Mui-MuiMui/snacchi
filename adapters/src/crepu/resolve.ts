import type { MediaRef, ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { textOf } from "../common/post-text";

// 利用者から届いた、くるっぷの画面の要素（2026-12-26、一覧と、投稿を開いた画面）：
// - 一覧の 1 件は <div data-item-index item="[object Object]">。広告も同じ箱に入る
// - 本文は #main_text（同じ id が投稿ごとにある）。題名があれば、すぐ前の p。名前の下の p に「@ID」
// - 投稿を開いた画面のコメントは #comment-block
// - 画像は https://cdn.crepu.net/files/<数字>/<uuid>.<拡張子>。アイコンも同じ形で、丸い（rounded-full）
// - 一覧には、投稿へのリンクも番号も書かれていない。投稿のページは https://crepu.net/post/<数字>
// - 「通知」のボタンは、下のナビと左のメニューの 2 つ。どちらもいつもページにあり、幅で片方が隠れる。
//   名前もリンクもないので、アイコンの形で見分ける。未読があると、アイコンの隣に数字の付いた丸が増える
// - 一覧と投稿の画面の画像は、長辺 600 px まで。大きく開くと、同じ URL の終わりに .origin が付く。
//   大きく開いた画面を囲む箱の作りは分からないので、.origin の画像があるかで見分ける
export const HOST = "crepu.net";
const POST_PATH = /^\/post\/(\d{1,20})(?:\/|$)/;
const IMAGE = /^(https:\/\/cdn\.crepu\.net\/files\/\d+\/([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})\.(jpg|jpeg|png|gif|webp|avif))(?:\.origin)?$/i;
const ACCOUNT = /^@\s*([A-Za-z0-9_-]{1,64})$/;
const ITEM = "[data-item-index]";
const BODY = "#main_text";
const COMMENTS = "#comment-block";
const MAX_DEPTH = 4;

const BELL = 'button svg path[d^="M24.7616 28.47"]';

export const bellButtons = (doc: Document): Element[] => Array.from(doc.querySelectorAll(BELL)).flatMap((p) => p.closest("button") ?? []);

export const pagePost = (loc: Location): string | null => POST_PATH.exec(loc.pathname)?.[1] ?? null;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const squeeze = (s: string): string => s.replace(/\s+/g, "");

interface Image {
  mediaId: string;
  url: string;
  ext: string;
  fallbackUrl: string;
}

// 元の大きさの画像。取れなければ、画面に出ている大きさのもの
function imageOf(img: Element): Image | null {
  const m = img.classList.contains("rounded-full") ? null : IMAGE.exec(img.getAttribute("src") ?? "");
  return m?.[1] && m[2] && m[3] ? { mediaId: m[2], url: `${m[1]}.origin`, ext: m[3].toLowerCase(), fallbackUrl: m[1] } : null;
}

const imagesIn = (box: Element): Element[] => Array.from(box.querySelectorAll("img")).filter((i) => imageOf(i) !== null);

// 触れた場所の画像。重なった箱の上でも、画像が 1 枚だけ入る箱まで外へたどる
function imageUnder(el: Element, root: Element | null): Element | null {
  if (imageOf(el)) return el;
  for (let box: Element | null = el; box; box = box === root ? null : box.parentElement) {
    const found = imagesIn(box);
    if (found.length > 0) return found.length === 1 ? found[0]! : null;
  }
  return null;
}

// 投稿の箱。一覧の 1 件か、投稿のページで本文が入る箱
function boxOf(el: Element): Element | null {
  const item = el.closest(ITEM);
  if (item || !pagePost(el.ownerDocument.location)) return item;
  // 本文と、名前の入った頭の部分の、両方が入るまで広げる
  let found: Element | null = null;
  for (let box: Element | null = el; box; box = box.parentElement) {
    if (!box.querySelector(BODY)) continue;
    found ??= box;
    if (accountOf(box)) return box;
  }
  return found;
}

// 一覧の 1 件を描くのに使われたデータ。ページの部品（React）が、要素に付けて持っている
function dataOf(item: Element): unknown {
  const key = Object.keys(item).find((k) => k.startsWith("__reactProps$"));
  const props = key ? (item as unknown as Rec)[key] : null;
  return isRecord(props) ? props.item : null;
}

// データの中の、画面の本文と同じ文を持つ記録の番号。形は決めつけず、文が合うものだけを信じる
function idFor(node: unknown, shown: string, depth = 0): string | null {
  if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return null;
  if (isRecord(node) && Number.isSafeInteger(node.id) && (node.id as number) > 0) {
    const same = Object.values(node).some((v) => typeof v === "string" && squeeze(v).startsWith(shown));
    if (same) return String(node.id);
  }
  for (const v of Object.values(node)) {
    const id = idFor(v, shown, depth + 1);
    if (id) return id;
  }
  return null;
}

const titleOf = (body: Element | null | undefined): Element | null => (body?.previousElementSibling?.tagName === "P" ? body.previousElementSibling : null);

// 本文の頭から、部品（ほかの人へのリンクなど）の手前まで。部品は、データの中では別の書き方になっている
function plainStart(body: Element | null | undefined): string {
  const all = squeeze(textOf(body) ?? "");
  const part = body?.querySelector("button, a")?.textContent;
  const cut = part ? squeeze(body?.textContent ?? "").indexOf(squeeze(part)) : -1;
  return (cut >= 0 ? all.slice(0, cut) : all).replace(/(?:…|\.{3})$/, "");
}

function postIdOf(box: Element): string | null {
  if (!box.matches(ITEM)) return pagePost(box.ownerDocument.location);
  const body = box.querySelector(BODY);
  const shown = plainStart(body) || plainStart(titleOf(body));
  return shown ? idFor(dataOf(box), shown) : null;
}

const accountOf = (box: Element): string | null => {
  for (const p of Array.from(box.querySelectorAll("p"))) {
    const id = ACCOUNT.exec(p.textContent?.trim() ?? "")?.[1];
    if (id) return id;
  }
  return null;
};

interface Touched {
  el: Element;
  box: Element | null; // 大きく開いた画像の、後ろの投稿が見つからなければ null
  image: Image | null;
}

const isLarge = (img: Element): boolean => /\.origin$/i.test(img.getAttribute("src") ?? "");

// 触れた投稿の箱と画像。大きく開いた画像の上なら、投稿は、後ろにある同じ画像から決める
function touched(doc: Document, x: number, y: number): Touched | null {
  const el = doc.elementFromPoint(x, y);
  if (!el) return null;
  const item = el.closest(ITEM);
  const img = imageUnder(el, item ?? el.closest(OVERLAY));
  const image = img && imageOf(img);
  if (image && (isLarge(img) || el.closest(OVERLAY))) {
    const same = imagesIn(doc.body).find((i) => i !== img && !isLarge(i) && imageOf(i)?.mediaId === image.mediaId);
    const behind = same ?? (pagePost(doc.location) ? doc.querySelector(BODY) : null);
    return { el, box: behind && boxOf(behind), image };
  }
  const box = el.closest(OVERLAY) ? null : boxOf(el);
  return box && { el, box, image };
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const at = touched(doc, x, y);
  const body = at?.box?.querySelector(BODY);
  if (!body || at?.el.closest(COMMENTS)) return null;
  // 本文の中の、アイコンの付いた部品は文字として残す。ほかのボタン（続きを読むなど）は本文ではない
  const copy = body.cloneNode(true) as Element;
  for (const b of Array.from(copy.querySelectorAll("button"))) if (b.querySelector("img")) b.replaceWith(b.textContent?.trim() ?? "");
  return [textOf(titleOf(body)), textOf(copy)].filter(Boolean).join("\n") || null;
}

export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const at = touched(doc, x, y);
  if (!at) return { ok: false, reason: "no_post" };
  const { box, image } = at;
  // 触れた画像が後ろの投稿に出ていなくても（枚数が多いときなど）、その画像は保存できる
  const shown = (box ? imagesIn(box) : []).flatMap((i) => imageOf(i) ?? []);
  const media: MediaRef[] = [];
  for (const i of image ? [...shown, image] : shown) {
    if (!media.some((m) => m.mediaId === i.mediaId)) media.push({ kind: "image", index: media.length, ...i });
  }
  const id = box ? postIdOf(box) : pagePost(doc.location);
  if (!id && media.length === 0 && !box?.querySelector(BODY)) return { ok: false, reason: "no_post" }; // 広告など
  return {
    ok: true,
    // 番号が分からなくても、画像と本文は使える
    post: { site: "crepu", postId: id ?? "unknown", account: (box && accountOf(box)) ?? "crepu", url: id ? `https://${HOST}/post/${id}` : null, media },
    hit: media.find((m) => m.mediaId === image?.mediaId)?.index ?? null,
  };
}
