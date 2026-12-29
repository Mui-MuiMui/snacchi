import { installMisskey } from "../misskey/install";
import type { SiteId } from "../protocol";

export const site: SiteId = "misskey_io";

export function install(win: Window & typeof globalThis): void {
  // ほかのサーバーから届いた投稿の画像と動画は、proxy のほうから配られる
  installMisskey(win, { site, host: "misskey.io", mediaHosts: ["media.misskeyusercontent.jp", "media.misskeyusercontent.com", "proxy.misskeyusercontent.jp"] });
}

if (typeof window !== "undefined") install(window);
