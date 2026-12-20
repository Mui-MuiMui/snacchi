import type { Timeline } from "./timeline";
import type { PostStore } from "./store";

const API = "/api/pommu/posts";

function urlOf(input: unknown): string {
  if (typeof input === "string") return input;
  if (input instanceof URL) return input.href;
  if (typeof input === "object" && input !== null && "url" in input) return String((input as { url: unknown }).url);
  return "";
}

function isPostsApi(url: string, win: Window): boolean {
  try {
    const u = new URL(url, win.location.href);
    return u.origin === win.location.origin && (u.pathname === API || u.pathname.startsWith(`${API}/`));
  } catch {
    return false;
  }
}

// fetch と XHR の投稿 API の応答を横取りして store とタイムラインの記録に渡す。ページの動作は変えない
export function hookNetwork(win: Window & typeof globalThis, store: PostStore, timeline: Timeline): void {
  const take = (url: string, text: string): void => {
    try {
      const posts = store.ingest(text);
      timeline.onResponse(new URL(url, win.location.href), posts);
    } catch {
      // 取り込みの失敗でページを壊さない
    }
  };

  const origFetch = win.fetch;
  if (typeof origFetch === "function") {
    win.fetch = function (this: unknown, ...args: Parameters<typeof fetch>) {
      const p = origFetch.apply(this, args);
      const url = urlOf(args[0]);
      if (isPostsApi(url, win)) p.then((r) => r.clone().text()).then((t) => take(url, t), () => {});
      return p;
    } as typeof fetch;
  }

  const proto = win.XMLHttpRequest.prototype;
  const origOpen = proto.open;
  proto.open = function (this: XMLHttpRequest, method: string, url: string | URL, ...rest: unknown[]) {
    const u = urlOf(url);
    if (isPostsApi(u, win)) {
      this.addEventListener("load", () => {
        if (this.responseType === "" || this.responseType === "text") take(u, this.responseText);
      });
    }
    return (origOpen as (...a: unknown[]) => void).call(this, method, url, ...rest);
  } as typeof proto.open;
}
