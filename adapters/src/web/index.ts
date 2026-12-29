import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { drawn } from "../common/drawn";
import { pageIcons } from "../common/page-icons";
import { hasPageBehind, isReading } from "../common/any-page";
import { isCovered, watchCover } from "../common/opened";
import { swipeFree } from "../common/swipe";
import { handOverWheel } from "../common/wheel";
import { Typed } from "../common/typed";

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
    nameAt: () => null,
    thumbAt: () => null,
    newItems: () => 0, // null だと「まだ数えられない」になり、アプリが聞き続ける
    refresh: () => (typed.mayHaveDraft() || opened() || isReading(win) ? "busy" : "reload"),
    hasDraft: () => typed.hasDraft(),
    swipeFree: (x, y) => swipeFree(doc, x, y, covered()),
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
  };
}

if (typeof window !== "undefined") install(window);
