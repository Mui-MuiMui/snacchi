import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { hasPageBehind, isReading } from "../common/any-page";
import { drawn } from "../common/drawn";
import { isCovered, watchOpened } from "../common/opened";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { Typed } from "../common/typed";
import { handOverWheel } from "../common/wheel";
import { pagePost, resolveAt, textAt } from "./resolve";

export const site: SiteId = "mixi2";

// 通信の応答は読まない。投稿は画面に出ているものだけから読む。
// ログインした画面の作りを確かめられないので、書きかけなどは、URL を指定したカラムと同じ見分け方にする
export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const doc = win.document;
  const typed = new Typed(win);
  const covered = (): boolean => isCovered(win, hasPageBehind);
  const opened = watchOpened(win, pagePost, hasPageBehind);
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => false, covered);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(doc, x, y),
    textAt: (x, y) => textAt(doc, x, y),
    newItems: () => 0, // 数えない。null だと、アプリが聞き続ける
    refresh: () => (typed.mayHaveDraft() || opened() || isReading(win) ? "busy" : "reload"),
    hasDraft: () => typed.hasDraft(),
    swipeFree: (x, y) => swipeFree(doc, x, y, covered()),
    columnsMoving,
    drawn: () => drawn(win),
  };
}

if (typeof window !== "undefined") install(window);
