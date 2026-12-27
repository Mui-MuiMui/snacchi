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
