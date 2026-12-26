import { describe, expect, it } from "vitest";
import { drawn } from "./drawn";

// jsdom は配置を計算しないので、画面のどこを見ても #t があることにする
const amountOf = (html: string, setup?: (el: Element) => void): number => {
  document.body.innerHTML = html;
  const el = document.getElementById("t")!;
  setup?.(el);
  document.elementFromPoint = () => el;
  return drawn(window).amount;
};
const loaded = (el: Element) => {
  Object.defineProperty(el, "complete", { value: true });
  Object.defineProperty(el, "naturalWidth", { value: 100 });
};

describe("drawn", () => {
  it("文と、読み込めた画像を数える", () => {
    expect(amountOf(`<p id="t">本文</p>`)).toBeGreaterThan(0);
    expect(amountOf(`<img id="t">`, loaded)).toBeGreaterThan(0);
    expect(amountOf(`<svg><path id="t"></path></svg>`)).toBeGreaterThan(0);
  });

  it("空のページ、仮の箱、読み込み中の画像は数えない", () => {
    expect(amountOf(`<div id="t"></div>`)).toBe(0);
    expect(amountOf(`<div id="t"> <span>文は別の場所</span></div>`)).toBe(0);
    expect(amountOf(`<img id="t" src="https://example.com/a.png">`)).toBe(0);
  });

  it("どのページを数えたかが分かる", () => {
    expect(drawn(window).page).toBe(performance.timeOrigin);
  });
});
