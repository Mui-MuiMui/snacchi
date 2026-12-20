import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { takeBackRightClick } from "../common/take-back-right-click";
import { newItems, refresh } from "./new-items";
import { resolveAt } from "./resolve";

export const site: SiteId = "chiact";

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  takeBackRightClick(win);
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => resolveAt(win.document, x, y),
    newItems: () => newItems(win.document),
    refresh: () => refresh(win.document),
  };
}

if (typeof window !== "undefined") install(window);
