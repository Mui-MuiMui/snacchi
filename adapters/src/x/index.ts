import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { isWriting } from "../common/refresh";
import { swipeFree } from "../common/swipe";
import { takeBackRightClick } from "../common/take-back-right-click";
import { hookNetwork } from "./hooks";
import { newItems, refresh } from "./new-items";
import { resolveAt } from "./resolve";
import { PostStore } from "./store";

export const site: SiteId = "x";

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  takeBackRightClick(win);
  hookNetwork(win, store);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, store, x, y),
    newItems: () => newItems(win.document),
    refresh: () => refresh(win.document),
    hasDraft: () => isWriting(win.document),
    swipeFree: (x, y) => swipeFree(win.document, x, y),
  };
}

if (typeof window !== "undefined") install(window);
