import { Bell, badge } from "../common/bell";
import { hookResponses } from "../common/hook-responses";
import { hookSocket } from "../common/hook-socket";
import { Likes } from "../common/likes";
import { installUnseen } from "../common/unseen-site";
import type { SiteId } from "../protocol";
import { likeRule } from "./likes";
import { bellButtons, pagePost, reader } from "./resolve";
import { NoteStore } from "./store";

// Misskey のサーバー 1 つ分。画面の作りはどのサーバーも同じなので、違うところだけを持つ
export interface MisskeyServer {
  site: SiteId;
  host: string;
  mediaHosts: string[]; // 画像と動画を配るホスト。アプリの側の許可リスト（site.rs、Model.kt）と同じ
}

// ノートの入った応答だけを読む。ログインや設定の応答には触らない
const NOTES = /^\/(?:api\/(?:notes|antennas|channels|clips|roles|users|i)\/(?:[a-z-]+-)?(?:timeline|notes|notifications(?:-grouped)?|favorites|mentions|featured|search|search-by-tag|show|children|conversation|replies|renotes)|notes\/[A-Za-z0-9]+\.json)$/;

export function installMisskey(win: Window & typeof globalThis, server: MisskeyServer): void {
  if ((win as { __snacchi?: unknown }).__snacchi) return;
  const store = new NoteStore(server.mediaHosts);
  if (win.location.hostname === server.host) {
    hookResponses(win, (url) => url.hostname === server.host && NOTES.test(url.pathname), (_url, text) => store.ingest(text));
    // 一覧に流れてくる新しいノートのうち、ほかのサーバーのものと、フォロワーだけのものは、ここにしか来ない
    hookSocket(win, (url) => url.hostname === server.host && url.pathname === "/streaming", (text) => store.ingest(text));
  }
  const read = reader(server, store);
  installUnseen(win, {
    site: server.site,
    pagePost,
    ...read,
    bell: new Bell(win, (doc) => badge(bellButtons(doc)), /^\/my\/notifications(\/|$)/),
    likes: new Likes(win, likeRule((el) => read.resolveFrom(win.document, el))),
  });
}
