import { expect, it } from "vitest";
import { textOf } from "./post-text";

const read = (html: string): string | null => {
  document.body.innerHTML = `<p>${html}</p>`;
  return textOf(document.querySelector("p"));
};

it("改行と絵文字を残し、前後の空白とボタンの文字は入れない", () => {
  expect(read('\n<span>一行目\n二行目<br>三行目</span><img alt="🌸"> <button>続きを読む</button>')).toBe("一行目\n二行目\n三行目🌸");
});

it("X が短く見せているリンクは、隠れた残りまでつなげる", () => {
  const link = '<a href="https://t.co/a"><span>https://</span>example.com/long<span>/path</span><span>…</span></a>';
  expect(read(`続く… ${link}`)).toBe("続く… https://example.com/long/path");
});

it("本文がなければ null", () => {
  expect(read(" <button>続きを読む</button>")).toBeNull();
  expect(textOf(null)).toBeNull();
});
