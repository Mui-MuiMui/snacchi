import type { PostStore } from "./store";

const isGraphql = (url: string): boolean => url.includes("/graphql/");

function urlOf(input: unknown): string {
  if (typeof input === "string") return input;
  if (input instanceof URL) return input.href;
  if (typeof input === "object" && input !== null && "url" in input) return String((input as { url: unknown }).url);
  return "";
}

// fetch と XHR の GraphQL 応答を横取りして store に渡す。ページの動作は変えない
export function hookNetwork(win: Window & typeof globalThis, store: PostStore): void {
  const origFetch = win.fetch;
  if (typeof origFetch === "function") {
    win.fetch = function (this: unknown, ...args: Parameters<typeof fetch>) {
      const p = origFetch.apply(this, args);
      try {
        if (isGraphql(urlOf(args[0]))) {
          p.then((r) => r.clone().text()).then((t) => store.ingest(t), () => {});
        }
      } catch {
        // 取り込みの失敗でページを壊さない
      }
      return p;
    } as typeof fetch;
  }

  const proto = win.XMLHttpRequest.prototype;
  const origOpen = proto.open;
  proto.open = function (this: XMLHttpRequest, method: string, url: string | URL, ...rest: unknown[]) {
    if (isGraphql(urlOf(url))) {
      this.addEventListener("load", () => {
        try {
          if (this.responseType === "" || this.responseType === "text") store.ingest(this.responseText);
        } catch {
          // 同上
        }
      });
    }
    return (origOpen as (...a: unknown[]) => void).call(this, method, url, ...rest);
  } as typeof proto.open;
}
