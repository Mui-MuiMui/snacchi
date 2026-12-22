import { vi } from "vitest";

// テスト用。jsdom は配置を計算しないので、すべての要素が同じ場所に見えていることにする
export function layout({ top = 60, visible = true } = {}): void {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(100, top, 200, 40));
  Object.defineProperty(HTMLElement.prototype, "checkVisibility", { configurable: true, writable: true, value: () => visible });
}
