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
  for (const path of ["/sample_01/status/1", "/sample_01/status/1/photo/2", "/sample_01/status/1/video/1"]) {
    window.history.pushState({}, "", path);
    expect(refresh()).toBe("busy");
  }
  window.history.pushState({}, "", "/home");
  expect(refresh()).toBe("reload");
});
