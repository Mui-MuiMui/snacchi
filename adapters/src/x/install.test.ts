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

it("自動更新で一覧に出た投稿を、触るまで新着に数える", () => {
  const { newItems, refresh } = (window as unknown as { __snacchi: { newItems(): number | null; refresh(): string } }).__snacchi;
  const post = (id: string) => `<article><a href="/sample_01/status/${id}"><time></time></a></article>`;
  const box = { width: 100, height: 20, top: 10, bottom: 30, left: 0, right: 100 };
  Element.prototype.getBoundingClientRect = () => box as DOMRect;
  Element.prototype.checkVisibility = () => true;
  document.body.innerHTML = "";
  expect(newItems()).toBeNull();
  document.body.innerHTML = post("2071111111111111111");
  window.dispatchEvent(new Event("wheel"));
  expect(newItems()).toBe(0);
  document.body.innerHTML += '<div role="button">2 件のポストを表示</div>';
  expect(newItems()).toBe(2);
  document.querySelector('[role="button"]')!.addEventListener("click", () => {
    document.body.innerHTML = post("2071111133333333333") + post("2071111122222222222") + post("2071111111111111111");
  });
  expect(refresh()).toBe("done");
  expect(newItems()).toBe(2);
  window.dispatchEvent(new Event("wheel"));
  expect(newItems()).toBe(0);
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
