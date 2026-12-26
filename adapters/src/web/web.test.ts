import { beforeEach, describe, expect, it, vi } from "vitest";
import { layout } from "../common/layout-stub";
import type { AdapterApi } from "../protocol";
import { install } from "./index";

const w = window as typeof window & { __snacchi?: AdapterApi };
let api: AdapterApi;

const show = (html: string): HTMLElement => {
  document.body.innerHTML = html;
  return document.body.querySelector<HTMLElement>("#t")!;
};
const type = (el: HTMLElement, text: string): void => {
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) el.value = text;
  else el.textContent = text;
  el.dispatchEvent(new InputEvent("input", { bubbles: true, composed: true }));
};

describe("URL を指定したカラムのアダプタ", () => {
  beforeEach(() => {
    layout();
    document.elementFromPoint = () => document.body.firstElementChild;
    window.scrollY = 0;
    show("<p>本文</p>");
    delete w.__snacchi;
    install(window);
    api = w.__snacchi!;
  });

  it("何もしていなければ再読み込みに任せる", () => {
    expect(api.refresh()).toBe("reload");
    expect(api.hasDraft()).toBe(false);
  });

  it("投稿は読まず、新着も数えない", () => {
    expect(api.resolveAt(1, 1)).toEqual({ ok: false, reason: "unsupported_page" });
    expect(api.newItems()).toBe(0);
  });

  it.each([
    ["複数行の欄", `<textarea id="t"></textarea>`],
    ["1 行の欄", `<input id="t">`],
    ["値のない contenteditable", `<div id="t" contenteditable></div>`],
    ["plaintext-only", `<div id="t" contenteditable="plaintext-only"></div>`],
  ])("書きかけの間は見送り、消したら更新する（%s）", (_, html) => {
    const el = show(html);
    type(el, "書きかけ");
    expect(api.hasDraft()).toBe(true);
    expect(api.refresh()).toBe("busy");
    type(el, " ");
    expect(api.hasDraft()).toBe(false);
    expect(api.refresh()).toBe("reload");
  });

  it("サイトが input を止めても、shadow DOM の中でも気づく", () => {
    const root = show(`<div id="t"></div>`).attachShadow({ mode: "open" });
    root.innerHTML = "<textarea></textarea>";
    const el = root.querySelector("textarea")!;
    el.addEventListener("input", (e) => e.stopImmediatePropagation());
    type(el, "書きかけ");
    expect(api.refresh()).toBe("busy");
  });

  it("投稿欄が閉じたら、書きかけではない", () => {
    const el = show(`<textarea id="t"></textarea>`);
    type(el, "書きかけ");
    el.remove();
    expect(api.refresh()).toBe("reload");
  });

  it("検索の文字は、打っている間だけ書きかけとみなす", () => {
    const el = show(`<input id="t" type="search">`);
    el.focus();
    type(el, "猫");
    expect(api.refresh()).toBe("busy");
    el.blur();
    expect(api.refresh()).toBe("reload");
  });

  it("チェックを入れただけなら、書きかけではない", () => {
    const el = show(`<input id="t" type="checkbox" value="on">`);
    el.dispatchEvent(new InputEvent("input", { bubbles: true }));
    expect(api.refresh()).toBe("reload");
  });

  it("中を読めない枠に触ったら更新しない。書きかけがあるとは言わない", () => {
    const el = show(`<iframe id="t"></iframe>`);
    vi.spyOn(document, "activeElement", "get").mockReturnValue(el);
    window.dispatchEvent(new Event("blur"));
    vi.restoreAllMocks();
    layout();
    expect(api.refresh()).toBe("busy");
    expect(api.hasDraft()).toBe(false);
    el.remove();
    expect(api.refresh()).toBe("reload");
  });

  it("下へ読み進めている間は見送る。中の箱を送る作りでも分かる", () => {
    window.scrollY = window.innerHeight;
    expect(api.refresh()).toBe("busy");
    window.scrollY = 0;
    const box = show(`<main id="t"><p>本文</p></main>`);
    box.scrollTop = window.innerHeight;
    expect(api.refresh()).toBe("busy");
    box.scrollTop = 0;
    expect(api.refresh()).toBe("reload");
  });

  it("ダイアログを開いている間は見送る", () => {
    show(`<div role="dialog" id="t">画像</div>`);
    expect(api.refresh()).toBe("busy");
    expect(api.swipeFree(1, 1)).toBe(false);
  });
});
