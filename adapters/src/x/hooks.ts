import { hookResponses } from "../common/hook-responses";
import type { PostStore } from "./store";
import type { Received } from "./new-items";

export function hookNetwork(win: Window & typeof globalThis, store: PostStore, received: Received): void {
  hookResponses(win, (url) => url.pathname.includes("/graphql/"), (url, text) => {
    store.ingest(text);
    received.onResponse(url, text);
  });
}
