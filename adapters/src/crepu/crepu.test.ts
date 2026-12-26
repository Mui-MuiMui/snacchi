// @vitest-environment-options {"url":"https://crepu.net/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { resolveAt, textAt } from "./resolve";

// 届いた要素の構造をまねた合成データ
const file = (n: string, ext = "png") => `https://cdn.crepu.net/files/419/00000000-0000-4000-8000-0000000000${n}.${ext}`;
const icon = `<img class="inline-block rounded-full h-12 w-12" src="${file("ff")}">`;
const picture = (n: string, ext?: string) => `<div class="aspect-[16/9] rounded-md" id="frame-${n}"><img class="object-cover rounded-md" src="${file(n, ext)}"></div>`;
const item = (index: number, body: string, media = "") => `<div data-index="${index}" data-item-index="${index}" item="[object Object]"><div>
  <div>${icon}<div><p>名前</p><p>
    @
    sample_user
  </p></div><button>…</button></div>
  <div><div><div id="main_text"><div class="whitespace-pre-line" data-body="${index}">${body}</div></div></div><div>${media}</div></div></div></div>`;
const give = (index: number, data: unknown): void => {
  Object.assign(document.querySelector(`[data-item-index="${index}"]`)!, { __reactProps$abc: { item: data } });
};
const at = (selector: string): void => {
  document.elementFromPoint = () => document.querySelector(selector);
};
const resolve = () => resolveAt(document, 0, 0);
const fixture: ResolveResult = JSON.parse(readFileSync(pathResolve(import.meta.dirname, "../../fixtures/resolve/crepu-image.json"), "utf8"));

beforeEach(() => window.history.pushState({}, "", "/home"));

describe("一覧", () => {
  beforeEach(() => {
    document.body.innerHTML = item(0, "一行目<br>二行目", picture("01") + picture("02", "jpg")) + `<div data-item-index="1"><div id="ad"><iframe></iframe></div></div>` + item(2, "別の投稿");
    give(0, { id: 7, type: "post", post: { id: 100, user: { id: 419, name: "名前" }, main_text: "一行目\n二行目", files: [{ id: 5 }] } });
  });

  it("画像の上なら hit。番号は、画面の本文と同じ文を持つ記録から取る", () => {
    at("#frame-02");
    expect(resolve()).toEqual(fixture);
    at('[data-body="0"]');
    expect(resolve()).toMatchObject({ hit: null, post: { postId: "100" } });
    expect(textAt(document, 0, 0)).toBe("一行目\n二行目");
  });

  it("番号が分からなければ URL は null。画像と本文は使える", () => {
    for (const data of [null, { id: 7 }, { id: 7, post: { id: 100, main_text: "違う文" } }]) {
      give(0, data);
      at("#frame-01");
      expect(resolve()).toMatchObject({ ok: true, hit: 0, post: { url: null, media: [{}, {}] } });
      expect(textAt(document, 0, 0)).toBe("一行目\n二行目");
    }
  });

  it("本文の中の部品は文字を残し、番号はその手前の文で探す", () => {
    document.body.innerHTML = item(0, `こんにちは<br><button>${icon}<span>相手</span></button>さん`);
    give(0, { id: 100, main_text: "こんにちは\n[[user:1]]さん" });
    at('[data-body="0"]');
    expect(textAt(document, 0, 0)).toBe("こんにちは\n相手さん");
    expect(resolve()).toMatchObject({ post: { postId: "100", media: [] } });
  });

  it("大きく開いた画像が後ろの一覧に出ていなくても、その画像は保存できる", () => {
    document.body.insertAdjacentHTML("beforeend", `<div><img id="big" src="${file("09")}.origin"></div>`);
    at("#big");
    expect(resolve()).toMatchObject({ ok: true, hit: 0, post: { url: null, account: "crepu", media: [{ url: `${file("09")}.origin`, ext: "png", fallbackUrl: file("09") }] } });
    expect(textAt(document, 0, 0)).toBeNull();
  });

  it("広告と、投稿の外では、投稿なし", () => {
    for (const id of ["#ad", "body"]) {
      at(id);
      expect(resolve()).toEqual({ ok: false, reason: "no_post" });
    }
  });

  it("大きく開いた画像の上では、後ろの同じ画像の投稿", () => {
    // 囲む箱がダイアログでも、ただの箱でもよい。画像の外側の余白に触れてもよい
    for (const role of ['role="dialog"', ""]) {
      document.querySelector("#viewer")?.remove();
      document.body.insertAdjacentHTML("beforeend", `<div id="viewer" ${role}><div id="veil"><img id="big" src="${file("02", "jpg")}.origin" alt="2ページ目"></div></div>`);
      for (const id of ["#big", "#veil"]) {
        at(id);
        expect(resolve()).toEqual(fixture);
        expect(textAt(document, 0, 0)).toBe("一行目\n二行目");
      }
    }
  });
});

it("「通知」のボタンの数字を数える。下のナビと左のメニューの、どちらに付いていてもよい", () => {
  const bell = (badge: string, label = "") => `<button type="button"><div class="relative"><svg><path d="M24.7616 28.47C27.8669 28.1023 30.918 27.3"></path></svg>${badge}</div>${label}</button>`;
  const other = '<button type="button"><svg><path d="M9.45799 32.208H15.292"></path></svg><span>あと 9 件</span></button>';
  const one = '<div class="rounded-full absolute right-0 top-0">1</div>';
  vi.spyOn(performance, "now").mockReturnValue(30_000);
  const w = window as unknown as { __snacchi?: AdapterApi };
  delete w.__snacchi;
  install(window);
  const count = (left: string, bottom: string) => {
    document.body.innerHTML = `<div>${other}${bell(left, "<span>通知</span>")}</div><div>${other}${bell(bottom)}</div>`;
    return w.__snacchi!.newItems();
  };
  expect(count("", one)).toBe(1);
  expect(count(one, "")).toBe(1);
  expect(count("", "")).toBe(0);
  document.body.innerHTML = other; // ログイン前など
  expect(w.__snacchi!.newItems()).toBeNull();
});

it("投稿のページでは、番号をページの URL から取り、題名も本文に入れる。コメントの上では本文を出さない", () => {
  window.history.pushState({}, "", "/post/100");
  document.body.innerHTML = `<div id="page"><div><div>${icon}<p>名前</p><p>@ sample_user</p></div><div><p>題名</p><div id="main_text"><div>本文</div></div><div>${picture("01")}</div></div></div>
    <div id="comment-block"><p id="comment">コメント</p></div></div>`;
  at("#frame-01");
  expect(resolve()).toMatchObject({ ok: true, hit: 0, post: { account: "sample_user", url: "https://crepu.net/post/100", media: [{}] } });
  expect(textAt(document, 0, 0)).toBe("題名\n本文");
  document.body.insertAdjacentHTML("beforeend", `<div><img id="big" src="${file("09")}.origin"></div>`);
  at("#big");
  expect(resolve()).toMatchObject({ hit: 1, post: { postId: "100", account: "sample_user", media: [{}, { url: `${file("09")}.origin` }] } });
  at("#comment");
  expect(resolve()).toMatchObject({ ok: true, post: { url: "https://crepu.net/post/100" } });
  expect(textAt(document, 0, 0)).toBeNull();
});
