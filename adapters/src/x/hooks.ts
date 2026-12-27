import { hookResponses } from "../common/hook-responses";
import type { HomeLists } from "./home-lists";
import type { PostStore } from "./store";

export function hookNetwork(win: Window & typeof globalThis, store: PostStore, lists: HomeLists): void {
  hookResponses(
    win,
    (url) => {
      if (!url.pathname.includes("/graphql/")) return false;
      lists.asked(url);
      return true;
    },
    (url, text) => {
      lists.answered(url);
      store.ingest(text);
    },
  );
}
