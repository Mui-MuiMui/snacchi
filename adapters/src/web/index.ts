import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { drawn } from "../common/drawn";
import { isCovered, watchCover } from "../common/opened";
import { isShown } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { handOverWheel } from "../common/wheel";
import { Typed } from "./typed";

export const site: SiteId = "web";

// URL を指定したカラムに入れるもの。どんなサイトか分からないので、投稿は読まず、通信の応答も覗かない
export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const doc = win.document;
  const typed = new Typed(win);
  const covered = (): boolean => isCovered(win, hasPageBehind);
  const opened = watchCover(win, hasPageBehind);
  const columnsMoving = handOverWheel(win, () => false, covered);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: () => ({ ok: false, reason: "unsupported_page" }),
    textAt: () => null,
    newItems: () => 0, // null だと「まだ数えられない」になり、アプリが聞き続ける
    refresh: () => (typed.mayHaveDraft() || opened() || isReading(win) ? "busy" : "reload"),
    hasDraft: () => typed.hasDraft(),
    swipeFree: (x, y) => swipeFree(doc, x, y, covered()),
    columnsMoving,
    drawn: () => drawn(win),
  };
}

// 画面を覆うものの後ろに、別の中身があるか。なければ、覆っているのではなく、ページ全体を固定して置く作り
function hasPageBehind(cover: Element): boolean {
  const { innerWidth: w, innerHeight: h } = cover.ownerDocument.defaultView!;
  for (let e = cover; e.parentElement; e = e.parentElement) {
    for (const s of Array.from(e.parentElement.children)) {
      if (s === e || !(s instanceof HTMLElement) || !isShown(s) || !s.textContent?.trim()) continue;
      const r = s.getBoundingClientRect();
      if (r.width * r.height >= (w * h) / 2) return true;
    }
  }
  return false;
}

// 下へ読み進めているか。ページ全体ではなく、中の箱を送る作りのサイトもある
export function isReading(win: Window): boolean {
  const far = win.innerHeight / 2;
  if (win.scrollY > far) return true;
  let e = win.document.elementFromPoint(win.innerWidth / 2, win.innerHeight / 2);
  for (; e; e = e.parentElement) if (e.scrollTop > far) return true;
  return false;
}

if (typeof window !== "undefined") install(window);
