import { Bell } from "../common/bell";
import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { bellButtons, pagePost, resolveAt, textAt } from "./resolve";

export const site: SiteId = "crepu";

export function install(win: Window & typeof globalThis): void {
  installUnseen(win, { site, pagePost, resolveAt, textAt, bell: new Bell(win, bellButtons) });
}

if (typeof window !== "undefined") install(window);
