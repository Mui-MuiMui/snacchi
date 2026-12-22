import type { AdapterApi, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { refreshPage } from "../common/refresh";
import { takeBackRightClick } from "../common/take-back-right-click";
import { hookNetwork } from "./hooks";
import { resolveAt } from "./resolve";
import { PostStore } from "./store";
import { Timeline } from "./timeline";

export const site: SiteId = "pommu";

export function install(win: Window & typeof globalThis): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const store = new PostStore();
  const timeline = new Timeline(win, win.fetch.bind(win)); // フックの前の fetch を使い、確認の応答を取り込まない
  takeBackRightClick(win);
  hookNetwork(win, store, timeline);

  // 最初の描画に埋め込まれた投稿は API を通らないので、描画後に埋め込みのデータから読む
  let nuxtRead = false;
  const readNuxt = (): void => {
    if (nuxtRead) return;
    const text = win.document.getElementById("__NUXT_DATA__")?.textContent;
    if (!text) return;
    nuxtRead = true;
    timeline.onInitialPosts(store.ingestNuxtScript(text));
  };
  if (win.document.readyState === "loading") win.document.addEventListener("DOMContentLoaded", readNuxt);
  else readNuxt();

  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site,
    resolveAt: (x, y) => {
      readNuxt();
      return resolveAt(win.document, store, x, y);
    },
    newItems: () => timeline.newItems(),
    // Pommu のタイムラインは自動更新されず、画面の操作で取り直せる箇所がない（同じタブを選び直してもキャッシュが出る）ので、再読み込みに任せる
    refresh: () => refreshPage(win.document),
  };
}

if (typeof window !== "undefined") install(window);
