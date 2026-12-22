function urlOf(input: unknown): string {
  if (typeof input === "string") return input;
  if (input instanceof URL) return input.href;
  if (typeof input === "object" && input !== null && "url" in input) return String((input as { url: unknown }).url);
  return "";
}

// ページが fetch と XHR で受け取った応答のうち、wants が選んだものの中身を take に渡す。ページの動作は変えない
export function hookResponses(
  win: Window & typeof globalThis,
  wants: (url: URL) => boolean,
  take: (url: URL, text: string) => void,
): void {
  // 取り込みの失敗でページを壊さない
  const safely = (f: () => void): void => {
    try {
      f();
    } catch {
      return;
    }
  };
  const wanted = (input: unknown): URL | null => {
    try {
      const url = new URL(urlOf(input), win.location.href);
      return wants(url) ? url : null;
    } catch {
      return null;
    }
  };

  const origFetch = win.fetch;
  if (typeof origFetch === "function") {
    win.fetch = function (this: unknown, ...args: Parameters<typeof fetch>) {
      const p = origFetch.apply(this, args);
      const url = wanted(args[0]);
      if (url) p.then((r) => r.clone().text()).then((t) => safely(() => take(url, t)), () => {});
      return p;
    } as typeof fetch;
  }

  const proto = win.XMLHttpRequest.prototype;
  const origOpen = proto.open;
  proto.open = function (this: XMLHttpRequest, method: string, input: string | URL, ...rest: unknown[]) {
    const url = wanted(input);
    if (url) {
      this.addEventListener("load", () => {
        if (this.responseType === "" || this.responseType === "text") safely(() => take(url, this.responseText));
      });
    }
    return (origOpen as (...a: unknown[]) => void).call(this, method, input, ...rest);
  } as typeof proto.open;
}
