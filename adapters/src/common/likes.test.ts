import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PostRef } from "../protocol";
import { clicked, Likes } from "./likes";

const post = (postId: string, media = 1): PostRef => ({
  site: "x", postId, account: "a", url: null,
  media: Array.from({ length: media }, (_, index) => ({ kind: "image", index, mediaId: `m${index}`, url: "https://pbs.twimg.com/media/A", ext: "jpg" })),
});

const button = (): HTMLElement => document.querySelector("button")!;
let abort: AbortController;
let media: number;

function likes(byUser: (e: Event) => boolean = () => true): Likes {
  // テストごとに window のリスナーを外す
  const win = { addEventListener: (t: string, f: EventListener, o: AddEventListenerOptions) => window.addEventListener(t, f, { ...o, signal: abort.signal }) };
  return new Likes(win as unknown as Window, {
    target: (e) => clicked(e, "button"),
    isLiked: (b) => b.hasAttribute("liked"),
    post: () => ({ ok: true, post: post("1", media), hit: null }),
  }, byUser);
}

// 本物のサイトのように、押すたびに付け外しする
beforeEach(() => {
  vi.useFakeTimers();
  abort = new AbortController();
  media = 1;
  document.body.innerHTML = "<button><i></i></button><p></p>";
  button().addEventListener("click", () => button().toggleAttribute("liked"));
});
afterEach(() => {
  abort.abort();
  vi.useRealTimers();
});

const press = (): void => {
  button().querySelector("i")!.dispatchEvent(new MouseEvent("click", { bubbles: true }));
};

describe("Likes", () => {
  it("いいねを付けた投稿を 1 度だけ渡す", () => {
    const l = likes();
    expect(l.take()).toEqual([]);
    press();
    expect(l.take().map((p) => p.postId)).toEqual(["1"]);
    expect(l.take()).toEqual([]);
  });

  it("前からいいね済みの投稿の取り消しと、すぐに取り消したいいねは渡さない", () => {
    const l = likes();
    l.take();
    button().setAttribute("liked", "");
    press();
    expect(l.take()).toEqual([]);
    press();
    press();
    expect(l.take()).toEqual([]);
  });

  it("サイトのスクリプトが押したものと、画像も動画もない投稿は渡さない", () => {
    const real = likes((e) => e.isTrusted);
    real.take();
    press();
    expect(real.take()).toEqual([]);
    press();
    const l = likes();
    l.take();
    media = 0;
    press();
    expect(l.take()).toEqual([]);
  });

  it("保存がオフの間（アプリが聞きに来ない間）のいいねは覚えない", () => {
    const l = likes();
    press();
    expect(l.take()).toEqual([]);
    press();
    vi.advanceTimersByTime(11_000);
    press();
    expect(l.take()).toEqual([]);
  });

  it("あとから付いたいいねも渡すが、2 分を過ぎたら待たない", () => {
    const l = likes();
    const late = (ms: number): number => {
      l.take();
      press();
      button().removeAttribute("liked"); // 付かなかった
      for (let t = 0; t < ms; t += 1000) {
        expect(l.take()).toEqual([]);
        vi.advanceTimersByTime(1000);
      }
      button().setAttribute("liked", "");
      const n = l.take().length;
      button().removeAttribute("liked");
      return n;
    };
    expect(late(60_000)).toBe(1);
    expect(late(130_000)).toBe(0);
  });
});
