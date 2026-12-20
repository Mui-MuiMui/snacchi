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
