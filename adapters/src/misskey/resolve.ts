import type { MediaRef, ResolveResult } from "../protocol";
import { textOf } from "../common/post-text";
import type { MisskeyServer } from "./install";
import { asAccount, srcsOf, type Note, type NoteFile, type NoteStore } from "./store";

// 調べた Misskey の画面（2026-12-29、misskey.io のログインなしで見られる画面と、公開されているソースで確認）：
// - クラス名はビルドのたびに変わるので使わない。アイコンのクラス（ti-*）と、_selectable などの共通のものは変わらない
// - ノートは article。中の header に、日時の付いた /notes/<ID> へのリンクがある。ノートのページの主役だけは、footer にある
// - 引用されたノートと、返信の元のノートは article ではなく、header だけが同じ形
// - リノートは、article の外に「〜がリノート」があり、article の中はもとのノート
// - 画像を大きく開くと、URL は変わらず、画面を覆う箱に画像だけが出る。role="dialog" はない
// - 「センシティブ」で隠れている画像は img に src がなく、動画は img も video もない
const NOTE_PATH = /^\/notes\/([A-Za-z0-9]{1,64})\/?$/;
const NOTE_LINK = 'a[href^="/notes/"]';

export const pagePost = (loc: Location): string | null => /^\/notes\/([A-Za-z0-9]+)/.exec(loc.pathname)?.[1] ?? null;

// スマホの幅では下のボタン、広い幅では左のメニュー
export const bellButtons = (doc: Document): Element[] => [
  ...Array.from(doc.querySelectorAll('a[href="/my/notifications"]')),
  ...Array.from(doc.querySelectorAll("button i.ti-bell")).flatMap((i) => i.closest("button") ?? []),
];

interface Found {
  root: Element | null; // 画像を大きく開いているときは null
  id: string;
  note: Note | undefined;
}

function idOf(box: Element): string | null {
  for (const a of Array.from(box.querySelectorAll(`:scope > * > header ${NOTE_LINK}, :scope > footer ${NOTE_LINK}`))) {
    const id = NOTE_PATH.exec(a.getAttribute("href") ?? "")?.[1];
    if (id) return id;
  }
  return null;
}

function coverOf(el: Element): Element | null {
  const win = el.ownerDocument.defaultView;
  for (let e: Element | null = el; e; e = e.parentElement) if (win?.getComputedStyle(e).position === "fixed") return e;
  return null;
}

const mediaIn = (box: Element): Element[] => (box.matches("img, video") ? [box] : Array.from(box.querySelectorAll("img, video")));
// 動く画像を止める設定では、src が別の URL になる。画像の data-marker の終わりは、いつもファイルの ID
const isFile = (e: Element, f: NoteFile): boolean => srcOf(e) !== "" && (srcsOf(f).includes(srcOf(e)) || e.getAttribute("data-marker")?.split(":").at(-1) === f.mediaId);
const srcOf = (e: Element): string => e.getAttribute("src") ?? e.querySelector("source")?.getAttribute("src") ?? "";

// 大きく開いた画像。前後の画像も隣に並んでいるので、1 つだけ入る箱まで外へたどる。まだ隠れている画像の上では null
function opened(store: NoteStore, el: Element): { note: Note; media: Element } | null {
  if (el.closest('[data-gallery-click-action="hidden"]')) return null;
  const cover = coverOf(el);
  for (let box: Element | null = cover && el; box && cover!.contains(box); box = box.parentElement) {
    const known = mediaIn(box).flatMap((e) => {
      const src = srcOf(e);
      const note = store.withFile(src);
      const file = note?.files.find((f) => srcsOf(f).includes(src));
      return note && file ? [{ note, media: e, id: file.mediaId }] : [];
    });
    if (known.length > 0) return new Set(known.map((k) => k.id)).size === 1 ? known[0]! : null;
  }
  return null;
}

function find(store: NoteStore, el: Element | null): Found | null {
  for (let box = el; box; box = box.parentElement) {
    const article = box.querySelector(":scope > article");
    const id = idOf(box) ?? (article && idOf(article));
    if (id) return { root: article ?? box, id, note: store.get(id) };
  }
  const note = el ? opened(store, el)?.note : undefined;
  return note ? { root: null, id: note.id, note } : null;
}

// 画像の上には、隠すボタンなどが重なっている
function mediaUnder(store: NoteStore, el: Element, root: Element | null): Element | null {
  if (!root) return opened(store, el)?.media ?? null;
  for (let box: Element | null = el; box && box !== root; box = box.parentElement) {
    if (box.matches("img, video")) return box;
    if (Array.from(box.children).some((c) => c.matches("button") && c.querySelector("i.ti-eye-off"))) return mediaIn(box)[0] ?? null;
  }
  return null;
}

// 「センシティブ」で隠れているものは、サイトで表示するまで渡さない
function visibleFiles(doc: Document, note: Note | undefined): NoteFile[] {
  if (!note?.files.some((f) => f.sensitive)) return note?.files ?? [];
  const all = mediaIn(doc.body);
  return note.files.filter((f) => !f.sensitive || all.some((e) => isFile(e, f)));
}

const accountOf = (root: Element | null): string =>
  asAccount(/^\/@([^/@]+)/.exec(root?.querySelector('a[href^="/@"]')?.getAttribute("href") ?? "")?.[1] ?? "");

export function reader(server: MisskeyServer, store: NoteStore) {
  const read = new WeakSet<Element>();
  // ノートのページでは、最初のノートがページに書き込まれている
  const at = (doc: Document, el: Element | null): (Found & { el: Element }) | null => {
    const written = doc.getElementById("misskey_clientCtx");
    if (written && !read.has(written)) {
      read.add(written);
      store.ingest(written.textContent ?? "");
    }
    const found = el && find(store, el);
    return found && { ...found, el };
  };

  const resolveFrom = (doc: Document, target: Element | null): ResolveResult => {
    if (doc.location.hostname !== server.host) return { ok: false, reason: "unsupported_page" };
    const found = at(doc, target);
    if (!found) return { ok: false, reason: "no_post" };
    const { el, root, id, note } = found;
    const files = visibleFiles(doc, note);
    const media = files.map(({ kind, mediaId, url, ext }, index): MediaRef => (kind === "video" ? { kind, index, mediaId, url, ext: "mp4" } : { kind, index, mediaId, url, ext }));
    const under = mediaUnder(store, el, root);
    const hit = under ? files.findIndex((f) => isFile(under, f)) : -1;
    return {
      ok: true,
      post: { site: server.site, postId: id, account: note?.account ?? accountOf(root), url: `https://${server.host}/notes/${id}`, media },
      hit: hit < 0 ? null : hit,
    };
  };

  return {
    resolveFrom,
    resolveAt: (doc: Document, x: number, y: number): ResolveResult => resolveFrom(doc, doc.elementFromPoint(x, y)),
    textAt: (doc: Document, x: number, y: number): string | null => {
      const found = at(doc, doc.elementFromPoint(x, y));
      return found?.note ? found.note.text || null : textOf(found?.root?.querySelector("._selectable"));
    },
    nameAt: (doc: Document, x: number, y: number): string | null => at(doc, doc.elementFromPoint(x, y))?.note?.name ?? null,
    thumbAt: (doc: Document, x: number, y: number): string | null => visibleFiles(doc, at(doc, doc.elementFromPoint(x, y))?.note)[0]?.thumb ?? null,
  };
}
