import { Bell } from "../common/bell";
import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { bellButtons, nameAt, pagePost, resolveAt, textAt } from "./resolve";

export const site: SiteId = "crepu";

export function install(win: Window & typeof globalThis): void {
  installUnseen(win, { site, pagePost, resolveAt, textAt, nameAt, bell: new Bell(win, bellButtons) });
}

if (typeof window !== "undefined") install(window);
