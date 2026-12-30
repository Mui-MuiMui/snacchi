// ページが WebSocket で受け取った文のうち、wants が選んだ接続のものを take に渡す。ページの動作は変えない
export function hookSocket(win: Window & typeof globalThis, wants: (url: URL) => boolean, take: (text: string) => void): void {
  const Original = win.WebSocket;
  if (typeof Original !== "function") return;
  win.WebSocket = class extends Original {
    constructor(...args: ConstructorParameters<typeof WebSocket>) {
      super(...args);
      if (!wants(new URL(this.url))) return;
      this.addEventListener("message", (e) => {
        try {
          if (typeof e.data === "string") take(e.data);
        } catch {
          return; // 取り込みの失敗でページを壊さない
        }
      });
    }
  };
}
