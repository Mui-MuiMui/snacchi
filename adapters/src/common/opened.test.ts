import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { watchOpened } from "./opened";

const postOf = (loc: Location): string | null => /^\/post\/\d+(?:\/photo)?/.exec(loc.pathname)?.[0] ?? null;
const go = (path: string) => window.history.pushState({}, "", path);
// 画面の真ん中にあるもの。jsdom は大きさを計算しないので、画面に対する割合で与える
const center = (html: string, size = 1) => {
  document.body.innerHTML = html;
  const root = document.body.firstElementChild!;
  root.getBoundingClientRect = () => new DOMRect(0, 0, window.innerWidth * size, window.innerHeight * size);
  document.elementFromPoint = () => document.getElementById("t");
};

const press = () => document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));

describe("watchOpened", () => {
  beforeEach(() => {
    go("/home");
    center('<main><p id="t">投稿</p></main>');
  });

  afterEach(() => void vi.useRealTimers());

  it("一覧から投稿や画像を開いている間だけ true", () => {
    const opened = watchOpened(window, postOf);
    expect(opened()).toBe(false);
    go("/post/1");
    expect(opened()).toBe(true);
    go("/post/1/photo");
    expect(opened()).toBe(true);
    go("/home");
    expect(opened()).toBe(false);
    go("/notifications");
    expect(opened()).toBe(false);
  });

  it("投稿から「戻る」で一覧に戻っても、1 分たつまでは true", () => {
    vi.useFakeTimers();
    const opened = watchOpened(window, postOf);
    go("/post/1");
    vi.advanceTimersByTime(120_000);
    go("/home");
    window.dispatchEvent(new PopStateEvent("popstate")); // jsdom の history.back() は、あとから動く
    expect(opened()).toBe(true);
    vi.advanceTimersByTime(59_000);
    expect(opened()).toBe(true);
    vi.advanceTimersByTime(1_000);
    expect(opened()).toBe(false);
  });

  it("最初から投稿のページなら、そこから画像や別の投稿を開いたときだけ true", () => {
    go("/post/1");
    const opened = watchOpened(window, postOf);
    expect(opened()).toBe(false);
    go("/post/1/photo");
    expect(opened()).toBe(true);
    go("/post/2");
    expect(opened()).toBe(true);
  });

  it("URL が変わらなくても、画面を覆うものやダイアログが出ていれば true", () => {
    const opened = watchOpened(window, postOf);
    press();
    center('<div style="position: fixed"><img id="t"></div>');
    expect(opened()).toBe(true);
    center('<div role="dialog"><p id="t"></p></div>', 0.4);
    expect(opened()).toBe(true);
  });

  it("触る前から出ているサイトのお知らせは、触っても数えない。閉じたあとに開いたものは、同じ要素でも数える", () => {
    const opened = watchOpened(window, postOf);
    center('<dialog open><p id="t">お知らせ</p></dialog>');
    const dialog = document.body.firstElementChild!;
    expect(opened()).toBe(false);
    press();
    expect(opened()).toBe(false);
    center('<main><p id="t">投稿</p></main>');
    press();
    document.body.replaceChildren(dialog);
    expect(opened()).toBe(true);
  });

  it("一部だけの固定の部品は数えない。真ん中に何もなくてもよい", () => {
    const opened = watchOpened(window, postOf);
    press();
    center('<div style="position: fixed"><p id="t"></p></div>', 0.4);
    expect(opened()).toBe(false);
    center("<p></p>");
    expect(opened()).toBe(false);
  });
});
