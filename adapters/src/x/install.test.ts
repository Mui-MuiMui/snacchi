// @vitest-environment-options {"url":"https://x.com/home"}
import { expect, it } from "vitest";
import { install } from "./index";

document.elementFromPoint = () => null; // jsdom にはない

it("window.__snacchi に約束の形で置かれ、二重に入れても同じもの", () => {
  const api = (window as unknown as { __snacchi: Record<string, unknown> }).__snacchi;
  expect(api).toMatchObject({ protocol: 1, site: "x" });
  install(window);
  expect((window as unknown as { __snacchi: unknown }).__snacchi).toBe(api);
  expect(JSON.stringify((api as { resolveAt: (x: number, y: number) => unknown }).resolveAt(0, 0))).toContain('"ok":false');
});

it("隠れたページにも見えていると伝える。隠れていると、X は通知の数を取りに行かない", () => {
  expect([document.visibilityState, document.hidden]).toEqual(["visible", false]);
});

it("一覧から投稿や画像を開いている間は、更新を見送る", () => {
  const { refresh } = (window as unknown as { __snacchi: { refresh(): string } }).__snacchi;
  expect(refresh()).toBe("reload");
  for (const path of ["/sample_01/status/1", "/sample_01/status/1/photo/2", "/sample_01/status/1/video/1", "/sample_01/photo", "/sample_01/header_photo"]) {
    window.history.pushState({}, "", path);
    expect(refresh()).toBe("busy");
  }
  window.history.pushState({}, "", "/home");
  expect(refresh()).toBe("reload");
});

it("1 行の入力欄に打っている間は、更新を見送る。GIF の検索など", () => {
  const { refresh } = (window as unknown as { __snacchi: { refresh(): string } }).__snacchi;
  document.body.innerHTML = '<input type="text"><input type="checkbox">';
  const [text, check] = Array.from(document.querySelectorAll("input"));
  if (!text || !check) throw new Error("欄がない");
  text.focus();
  expect(refresh()).toBe("reload"); // まだ何も打っていない
  text.value = "ねこ";
  expect(refresh()).toBe("busy");
  check.focus(); // 検索の欄は、使い終わったあとも文字が残る
  expect(refresh()).toBe("reload");
  document.body.innerHTML = "";
});

it("ホーム上部のタブでリストを出している間は、タブが戻らないように読み込み直さない", () => {
  const { refresh } = (window as unknown as { __snacchi: { refresh(): string } }).__snacchi;
  const select = (at: number) => {
    document.body.innerHTML = ["おすすめ", "フォロー中", "絵"].map((t, i) => `<div role="tab" aria-selected="${i === at}">${t}</div>`).join("") + '<div role="button">3 件のポストを表示</div>';
  };
  const box = HTMLElement.prototype.getBoundingClientRect;
  HTMLElement.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 100, 20);
  HTMLElement.prototype.checkVisibility = () => true;
  let clicks = 0;
  document.body.addEventListener("click", () => clicks++);
  select(2);
  Object.defineProperty(window, "scrollY", { value: window.innerHeight, configurable: true });
  expect([refresh(), clicks]).toEqual(["done", 0]); // 下を読んでいる間は押さない
  Object.defineProperty(window, "scrollY", { value: 0, configurable: true });
  expect([refresh(), clicks]).toEqual(["done", 1]); // X の部品があれば押す
  document.querySelector('[role="button"]')?.remove();
  expect([refresh(), clicks]).toEqual(["done", 1]);
  select(1);
  document.querySelector('[role="button"]')?.remove();
  expect(refresh()).toBe("reload");
  document.body.innerHTML = "";
  HTMLElement.prototype.getBoundingClientRect = box;
});

it("画像や動画を開いている間は、横の動きをサイトに任せる。投稿の詳細では使える", () => {
  const { swipeFree } = (window as unknown as { __snacchi: { swipeFree(x: number, y: number): boolean } }).__snacchi;
  document.elementFromPoint = () => document.body;
  for (const [path, free] of [
    ["/home", true],
    ["/sample_01/status/1", true],
    ["/photo_club/status/1", true],
    ["/sample_01/status/1/photo/2", false],
    ["/sample_01/status/1/video/1", false],
    ["/sample_01/photo", false],
    ["/sample_01/header_photo", false],
  ] as const) {
    window.history.pushState({}, "", path);
    expect([path, swipeFree(1, 1)]).toEqual([path, free]);
  }
});
