import { describe, expect, it } from "vitest";
import { pageIcons } from "./page-icons";

const head = (html: string): void => {
  document.head.innerHTML = html;
};
const page = "https://site.example/a/b?c";
const fallback = "https://site.example/favicon.ico";

describe("ページのアイコン", () => {
  it("ホーム画面用、大きいもの、SVG、小さいものの順に並べる", () => {
    head(`
      <link rel="shortcut icon" href="https://site.example/16.png" sizes="16x16">
      <link rel="icon" href="https://site.example/a.svg" type="image/svg+xml">
      <link rel="icon" href="https://site.example/32.png" sizes="32x32">
      <link rel="icon" href="https://site.example/192.png" sizes="192x192">
      <link rel="apple-touch-icon" href="https://site.example/touch.png">
    `);
    expect(pageIcons(document, page).slice(0, 4)).toEqual([
      "https://site.example/touch.png",
      "https://site.example/192.png",
      "https://site.example/a.svg",
      "https://site.example/32.png",
    ]);
  });

  it("相対パスを絶対 URL にし、アイコンでないリンクと重なりは除く", () => {
    head(`
      <base href="https://site.example/dir/">
      <link rel="stylesheet" href="a.css">
      <link rel="mask-icon" href="mask.svg">
      <link rel="icon" href="i.png">
      <link rel="shortcut icon" href="i.png">
    `);
    expect(pageIcons(document, page).filter((u) => u !== fallback)).toEqual(["https://site.example/dir/i.png"]);
  });

  it("https と、ページに書き込まれた画像だけを返す", () => {
    head(`
      <link rel="icon" href="data:image/png;base64,AAAA">
      <link rel="icon" href="http://site.example/i.png">
      <link rel="icon" href="javascript:alert(1)">
      <link rel="icon" href="data:text/html,x">
    `);
    expect(pageIcons(document, page).filter((u) => u !== fallback)).toEqual(["data:image/png;base64,AAAA"]);
  });

  it("暗い画面用は後に回す", () => {
    head(`
      <link rel="icon" href="https://site.example/dark.svg" type="image/svg+xml" media="(prefers-color-scheme: dark)">
      <link rel="icon" href="https://site.example/light.svg" type="image/svg+xml">
    `);
    expect(pageIcons(document, page).slice(0, 2)).toEqual(["https://site.example/light.svg", "https://site.example/dark.svg"]);
  });

  it("多くても 5 つまで", () => {
    head(Array.from({ length: 9 }, (_, i) => `<link rel="icon" href="https://site.example/${i}.png">`).join(""));
    expect(pageIcons(document, page).length).toBe(5);
  });

  it("指定がないページでも、/favicon.ico を試せる", () => {
    head("");
    expect(pageIcons(document, page)).toEqual([fallback]);
  });
});
