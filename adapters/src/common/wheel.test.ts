import { beforeEach, describe, expect, it, vi } from "vitest";
import { handOverWheel } from "./wheel";

// jsdom は大きさを計算しないので、はみ出しは属性で与える
const POST = `<article><p id="text">本文</p><img id="single"><video id="video"></video>
  <div id="images" style="overflow-x: auto"><img id="multi"></div></article>`;
const sent: number[] = [];
let viewing = false;
let now = 0;
let under = "text";

(window as unknown as { chrome: unknown }).chrome = { webview: { postMessage: (m: { dx: number }) => sent.push(m.dx) } };
vi.spyOn(performance, "now").mockImplementation(() => now);
document.elementFromPoint = () => document.getElementById(under);
// 自作のイベントは isTrusted が偽になるので、リスナーを受け取って直接呼ぶ
let onWheel: (e: unknown) => void = () => {};
const realAdd = window.addEventListener.bind(window);
window.addEventListener = ((type: string, fn: never, opt: { passive?: boolean }) => {
  if (type === "wheel" && opt.passive) onWheel = fn;
  else realAdd(type, fn, opt);
}) as typeof window.addEventListener;
const columnsMoving = handOverWheel(window, () => viewing);

const wheel = (id: string, dx: number, over: object = {}): number[] => {
  under = id;
  sent.length = 0;
  onWheel({ isTrusted: true, ctrlKey: false, deltaX: dx, deltaY: 0, clientX: 1, clientY: 1, ...over });
  return [...sent];
};

describe("handOverWheel", () => {
  beforeEach(() => {
    now += 10_000;
    viewing = false;
    document.body.innerHTML = POST;
    const images = document.getElementById("images")!;
    Object.defineProperty(images, "scrollWidth", { value: 800 });
    Object.defineProperty(images, "clientWidth", { value: 400 });
  });

  it.each(["text", "single", "video"])("%s の上では、カラムを動かす", (id) => {
    expect(wheel(id, 100)).toEqual([100]);
    expect(wheel(id, -30)).toEqual([-30]);
  });

  it("複数の画像の上では、端まで送ってあってもカラムを動かさない", () => {
    expect(wheel("multi", 100)).toEqual([]);
    document.getElementById("images")!.scrollLeft = 400;
    now += 10_000;
    expect(wheel("multi", 100)).toEqual([]);
  });

  it("画像を大きく開いている間は、カラムを動かさない", () => {
    viewing = true;
    expect(wheel("text", 100)).toEqual([]);
  });

  it("縦のスクロール、拡大、サイトのスクリプトが作った動きでは、カラムを動かさない", () => {
    expect(wheel("text", 10, { deltaY: 100 })).toEqual([]);
    expect(wheel("text", 100, { ctrlKey: true })).toEqual([]);
    expect(wheel("text", 100, { isTrusted: false })).toEqual([]);
  });

  it("ひと続きの動きは、ポインタの下が入れ替わっても同じものを動かす", () => {
    wheel("text", 100);
    now += 100;
    expect(wheel("multi", 100)).toEqual([100]);
    now += 1000;
    expect(wheel("multi", 100)).toEqual([]);
    now += 100;
    expect(wheel("text", 100)).toEqual([]);
  });

  it("ほかのカラムから続いている動きは、複数の画像の上に来てもカラムを動かし、画像は送らせない", () => {
    columnsMoving();
    now += 100;
    expect(wheel("multi", 100)).toEqual([100]);
    const e = new WheelEvent("wheel", { deltaX: 100, cancelable: true });
    window.dispatchEvent(e);
    expect(e.defaultPrevented).toBe(true);
  });
});
