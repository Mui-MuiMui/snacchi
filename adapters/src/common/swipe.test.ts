import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { swipeFree } from "./swipe";

// jsdom は大きさを計算しないので、はみ出しは属性で与える
const wide = (e: Element, scroll = 800, client = 400) => {
  Object.defineProperty(e, "scrollWidth", { configurable: true, value: scroll });
  Object.defineProperty(e, "clientWidth", { configurable: true, value: client });
};
// jsdom は touch-action を知らないので、style 属性から読んで足す
const realStyle = window.getComputedStyle.bind(window);
window.getComputedStyle = ((e: Element) => {
  const touchAction = /touch-action:\s*([^;"]+)/.exec(e.getAttribute("style") ?? "")?.[1] ?? "auto";
  return Object.assign(realStyle(e), { touchAction });
}) as typeof window.getComputedStyle;
const at = (html: string, setup?: (root: Element) => void, viewing = false): boolean => {
  document.body.innerHTML = html;
  const root = document.body.firstElementChild!;
  setup?.(root);
  document.elementFromPoint = () => document.getElementById("t");
  return swipeFree(document, 1, 1, viewing);
};

describe("swipeFree", () => {
  beforeEach(() => (document.body.innerHTML = ""));
  afterEach(() => window.getSelection()?.removeAllRanges());

  it("ふつうの投稿の上では、カラムの切り替えに使える", () => {
    expect(at(`<article><p id="t">本文</p></article>`)).toBe(true);
    expect(at(`<div style="touch-action: manipulation"><p id="t">x</p></div>`)).toBe(true);
    expect(at(`<div style="touch-action: pan-x pan-y"><p id="t">x</p></div>`)).toBe(true);
  });

  it("横に動く部品の上では、サイトに任せる", () => {
    expect(at(`<div style="touch-action: pan-y pinch-zoom"><img id="t"></div>`)).toBe(false);
    expect(at(`<nav style="overflow-x: auto"><a id="t">タブ</a></nav>`, wide)).toBe(false);
    expect(at(`<div style="overflow-x: hidden"><div style="transform: translateX(-10px)"><img id="t"></div></div>`, wide)).toBe(false);
  });

  it("はみ出していない横スクロールと、ただ切り取っているだけの箱は気にしない", () => {
    expect(at(`<nav style="overflow-x: auto"><a id="t">タブ</a></nav>`, (e) => wide(e, 400))).toBe(true);
    expect(at(`<div style="overflow-x: hidden"><div><p id="t">x</p></div></div>`, wide)).toBe(true);
  });

  it("画像の拡大表示、入力欄、動画の上では使わない", () => {
    expect(at(`<div role="dialog"><img id="t"></div>`)).toBe(false);
    expect(at(`<div><img id="t"></div>`, undefined, true)).toBe(false);
    expect(at(`<div contenteditable="true"><span id="t">書きかけ</span></div>`)).toBe(false);
    expect(at(`<video id="t"></video>`)).toBe(false);
  });

  it("何もない場所と、文字を選んでいる間は使わない", () => {
    expect(at(`<p>x</p>`)).toBe(false);
    document.body.innerHTML = `<p id="t">文字</p>`;
    const range = document.createRange();
    range.selectNodeContents(document.getElementById("t")!);
    window.getSelection()!.addRange(range);
    expect(swipeFree(document, 1, 1, false)).toBe(false);
  });
});
