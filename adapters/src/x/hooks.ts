import { hookResponses } from "../common/hook-responses";
import type { PostStore } from "./store";

export function hookNetwork(win: Window & typeof globalThis, store: PostStore): void {
  hookResponses(win, (url) => url.pathname.includes("/graphql/"), (_url, text) => store.ingest(text));
}
