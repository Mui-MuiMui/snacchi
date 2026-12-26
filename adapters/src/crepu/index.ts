import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { pagePost, resolveAt, textAt } from "./resolve";

export const site: SiteId = "crepu";

export function install(win: Window & typeof globalThis): void {
  installUnseen(win, { site, pagePost, resolveAt, textAt });
}

if (typeof window !== "undefined") install(window);
