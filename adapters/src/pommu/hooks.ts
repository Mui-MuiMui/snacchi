import { hookResponses } from "../common/hook-responses";
import type { PostStore } from "./store";
import type { Timeline } from "./timeline";

const API = "/api/pommu/posts";

export function hookNetwork(win: Window & typeof globalThis, store: PostStore, timeline: Timeline): void {
  hookResponses(
    win,
    (url) => url.origin === win.location.origin && (url.pathname === API || url.pathname.startsWith(`${API}/`)),
    (url, text) => timeline.onResponse(url, store.ingest(text)),
  );
}
