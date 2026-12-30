import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { nameAt, pagePost, resolveAt, textAt, thumbAt } from "./resolve";

export const site: SiteId = "mixi2";

export function install(win: Window & typeof globalThis): void {
  installUnseen(win, { site, pagePost, resolveAt, textAt, nameAt, thumbAt });
}

if (typeof window !== "undefined") install(window);
