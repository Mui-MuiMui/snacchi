import type { ResolveResult } from "../protocol";
import { OVERLAY } from "../common/opened";
import { nameOf, textOf } from "../common/post-text";

// 利用者から届いた、くるっぷの画面の要素（2026-12-26、一覧と、投稿を開いた画面）：
// - 一覧の 1 件は <div data-item-index item="[object Object]">。広告も同じ箱に入る
// - 本文は #main_text（同じ id が投稿ごとにある）。題名があれば、すぐ前の p。名前の下の p に「@ID」。名前の p だけ、div に包まれている
// - 投稿を開いた画面のコメントは #comment-block
// - 一覧の画面には、投稿へのリンクも番号も書かれていない（dataOf）。投稿のページは https://crepu.net/post/<数字>
// - 「通知」のボタンは、下のナビと左のメニューの 2 つ。どちらもいつもページにあり、幅で片方が隠れる。
//   名前もリンクもないので、アイコンの形で見分ける。未読があると、アイコンの隣に数字の付いた丸が増える
// 画像は読まない。くるっぷは、ブラウザからの画像の保存をできなくしている
export const HOST = "crepu.net";
const POST_PATH = /^\/post\/(\d{1,20})(?:\/|$)/;
const ACCOUNT = /^@\s*([A-Za-z0-9_-]{1,64})$/;
const ITEM = "[data-item-index]";
const BODY = "#main_text";
const COMMENTS = "#comment-block";

const BELL = 'button svg path[d^="M24.7616 28.47"]';

export const bellButtons = (doc: Document): Element[] => Array.from(doc.querySelectorAll(BELL)).flatMap((p) => p.closest("button") ?? []);

export const pagePost = (loc: Location): string | null => POST_PATH.exec(loc.pathname)?.[1] ?? null;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const squeeze = (s: string): string => s.replace(/\s+/g, "");

// 投稿の箱。一覧の 1 件か、投稿のページで本文が入る箱
function boxOf(el: Element): Element | null {
  const item = el.closest(ITEM);
  if (item || !pagePost(el.ownerDocument.location)) return item;
  // 本文と、名前の入った頭の部分の、両方が入るまで広げる
  let found: Element | null = null;
  for (let box: Element | null = el; box; box = box.parentElement) {
    if (!box.querySelector(BODY)) continue;
    found ??= box;
    if (authorOf(box)) return box;
  }
  return found;
}

// 一覧の 1 件を描くのに使われたデータ。ページの部品（React）が、要素に付けて持っている。
// 投稿の番号は post_id、題名は post_title、本文は post_main_text。リポストなら repost_id が 0 ではない
function dataOf(item: Element): Rec | null {
  const key = Object.keys(item).find((k) => k.startsWith("__reactProps$"));
  const props = key ? (item as unknown as Rec)[key] : null;
  return isRecord(props) && isRecord(props.item) ? props.item : null;
}

const titleOf = (body: Element | null | undefined): Element | null => (body?.previousElementSibling?.tagName === "P" ? body.previousElementSibling : null);

// 本文の頭から、部品（ほかの人へのリンクなど）の手前まで。部品は、データの中では別の書き方になっている
function plainStart(body: Element | null | undefined): string {
  const all = squeeze(textOf(body) ?? "");
  const part = body?.querySelector("button, a")?.textContent;
  const cut = part ? squeeze(body?.textContent ?? "").indexOf(squeeze(part)) : -1;
  return (cut >= 0 ? all.slice(0, cut) : all).replace(/(?:…|\.{3})$/, "");
}

// 番号は、同じデータの題名と本文が、画面に出ているものと合うときだけ信じる
function postIdOf(box: Element): string | null {
  if (!box.matches(ITEM)) return pagePost(box.ownerDocument.location);
  const data = dataOf(box);
  const id = data?.post_id;
  if (!data || !Number.isSafeInteger(id) || (id as number) <= 0) return null;
  const body = box.querySelector(BODY);
  const shown = [
    [plainStart(titleOf(body)), data.post_title],
    [plainStart(body), data.post_main_text],
  ].filter(([text]) => text);
  if (!shown.every(([text, v]) => typeof v === "string" && squeeze(v).startsWith(text as string))) return null;
  // 比べる文のないリポストは、どちらの投稿の番号か確かめられない
  return shown.length === 0 && data.repost_id ? null : String(id);
}

// 「@ID」の p と、すぐ前の箱に入った、表示名の p
function authorOf(box: Element): { account: string; name: string | null } | null {
  for (const p of Array.from(box.querySelectorAll("p"))) {
    const account = ACCOUNT.exec(p.textContent?.trim() ?? "")?.[1];
    const before = p.previousElementSibling;
    if (account) return { account, name: nameOf(textOf(before?.matches("p") ? before : before?.querySelector("p"))) };
  }
  return null;
}

// 触れた投稿の箱。上に開いたもの（大きく開いた画像など）の上では、投稿なし
function touched(doc: Document, x: number, y: number): { el: Element; box: Element } | null {
  const el = doc.elementFromPoint(x, y);
  const box = el && !el.closest(OVERLAY) ? boxOf(el) : null;
  return el && box && { el, box };
}

export function nameAt(doc: Document, x: number, y: number): string | null {
  const box = touched(doc, x, y)?.box;
  return (box && authorOf(box)?.name) ?? null;
}

export function textAt(doc: Document, x: number, y: number): string | null {
  const at = touched(doc, x, y);
  const body = at?.box.querySelector(BODY);
  if (!body || at?.el.closest(COMMENTS)) return null;
  // 本文の中の、アイコンの付いた部品は文字として残す。ほかのボタン（続きを読むなど）は本文ではない
  const copy = body.cloneNode(true) as Element;
  for (const b of Array.from(copy.querySelectorAll("button"))) if (b.querySelector("img")) b.replaceWith(b.textContent?.trim() ?? "");
  return [textOf(titleOf(body)), textOf(copy)].filter(Boolean).join("\n") || null;
}

export function resolveAt(doc: Document, x: number, y: number): ResolveResult {
  if (doc.location.hostname !== HOST) return { ok: false, reason: "unsupported_page" };
  const box = touched(doc, x, y)?.box;
  const id = box && postIdOf(box);
  if (!box || (!id && !textOf(box.querySelector(BODY)))) return { ok: false, reason: "no_post" }; // 広告など
  return {
    ok: true,
    // 番号が分からなくても、本文は使える
    post: { site: "crepu", postId: id ?? "unknown", account: authorOf(box)?.account ?? "crepu", url: id ? `https://${HOST}/post/${id}` : null, media: [] },
    hit: null,
  };
}
