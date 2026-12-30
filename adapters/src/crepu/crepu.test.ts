// @vitest-environment-options {"url":"https://crepu.net/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { nameAt, resolveAt, textAt } from "./resolve";

// 届いた要素の構造をまねた合成データ
const file = (n: string, ext = "png") => `https://cdn.crepu.net/files/419/00000000-0000-4000-8000-0000000000${n}.${ext}`;
const icon = `<img class="inline-block rounded-full h-12 w-12" src="${file("ff")}">`;
const picture = (n: string, ext?: string) => `<div class="aspect-[16/9] rounded-md" id="frame-${n}"><img class="object-cover rounded-md" src="${file(n, ext)}"></div>`;
const item = (index: number, body: string, media = "") => `<div data-index="${index}" data-item-index="${index}" item="[object Object]"><div>
  <div>${icon}<div><div><p>名前</p></div><p>
    @
    sample_user
  </p></div><button>…</button></div>
  <div><div><div id="main_text"><div class="whitespace-pre-line" data-body="${index}">${body}</div></div></div><div>${media}</div></div></div></div>`;
const give = (index: number, data: unknown): void => {
  Object.assign(document.querySelector(`[data-item-index="${index}"]`)!, { __reactProps$abc: { item: data } });
};
const data = (over: object = {}) => ({ post_id: 100, post_title: "", post_main_text: "一行目\n二行目", repost_id: 0, repost_user_id: 0, tags: [{ id: 5, pivot: { post_id: 100 } }], ...over });
const at = (selector: string): void => {
  document.elementFromPoint = () => document.querySelector(selector);
};
const resolve = () => resolveAt(document, 0, 0);
const fixture: ResolveResult = JSON.parse(readFileSync(pathResolve(import.meta.dirname, "../../fixtures/resolve/crepu-post.json"), "utf8"));

beforeEach(() => window.history.pushState({}, "", "/home"));

describe("一覧", () => {
  beforeEach(() => {
    document.body.innerHTML = item(0, "一行目<br>二行目", picture("01") + picture("02", "jpg")) + `<div data-item-index="1"><div id="ad"><iframe></iframe></div></div>` + item(2, "別の投稿");
    give(0, data());
  });

  it("番号は、画面と同じ文を持つデータの post_id。画像の上でも、画像は渡さない", () => {
    for (const s of ["#frame-02", '[data-body="0"]']) {
      at(s);
      expect(resolve()).toEqual(fixture);
      expect(textAt(document, 0, 0)).toBe("一行目\n二行目");
    }
  });

  it("番号が分からなければ URL は null。本文は使える", () => {
    for (const d of [null, { id: 100 }, data({ post_id: "x" }), data({ post_id: 0 }), data({ post_main_text: "違う文" })]) {
      give(0, d);
      at("#frame-01");
      expect(resolve()).toMatchObject({ ok: true, post: { url: null, media: [] } });
      expect(textAt(document, 0, 0)).toBe("一行目\n二行目");
    }
  });

  it("本文の中の部品は文字を残し、番号はその手前の文で探す", () => {
    document.body.innerHTML = item(0, `こんにちは<br><button>${icon}<span>相手</span></button>さん`);
    give(0, data({ post_main_text: "こんにちは\n[[user:1]]さん" }));
    at('[data-body="0"]');
    expect(textAt(document, 0, 0)).toBe("こんにちは\n相手さん");
    expect(resolve()).toMatchObject({ post: { postId: "100", media: [] } });
  });

  it("リポストは、画面の文と合うときだけ番号を使う", () => {
    at("#frame-01");
    give(0, data({ repost_id: 7, repost_user_id: 3 }));
    expect(resolve()).toMatchObject({ post: { postId: "100" } });
    give(0, data({ repost_id: 7, repost_user_id: 3, post_main_text: "リポストした人の文" }));
    expect(resolve()).toMatchObject({ post: { url: null } });
  });

  it("文のない投稿は、リポストでなければ番号を使う", () => {
    document.body.innerHTML = item(0, "", picture("01"));
    at("#frame-01");
    give(0, data({ post_main_text: "" }));
    expect(resolve()).toMatchObject({ post: { postId: "100" } });
    give(0, data({ post_main_text: "", repost_id: 7 }));
    expect(resolve()).toEqual({ ok: false, reason: "no_post" });
  });

  it("題名も合うか確かめる", () => {
    document.body.innerHTML = item(0, "本文").replace('<div id="main_text">', '<p>題名</p><div id="main_text">');
    at('[data-body="0"]');
    give(0, data({ post_title: "題名", post_main_text: "本文" }));
    expect(resolve()).toMatchObject({ post: { postId: "100" } });
    give(0, data({ post_title: "別の題名", post_main_text: "本文" }));
    expect(resolve()).toMatchObject({ post: { url: null } });
  });

  it("広告と、投稿の外では、投稿なし", () => {
    for (const id of ["#ad", "body"]) {
      at(id);
      expect(resolve()).toEqual({ ok: false, reason: "no_post" });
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
  document.body.innerHTML = `<div id="page"><div><div>${icon}<div><div><p>名前</p></div><p>@ sample_user</p></div></div><div><p>題名</p><div id="main_text"><div>本文</div></div><div>${picture("01")}</div></div></div>
    <div id="comment-block"><p id="comment">コメント</p></div></div>`;
  at("#frame-01");
  expect(resolve()).toMatchObject({ ok: true, hit: null, post: { account: "sample_user", url: "https://crepu.net/post/100", media: [] } });
  expect(textAt(document, 0, 0)).toBe("題名\n本文");
  expect(nameAt(document, 0, 0)).toBe("名前");
  at("#comment");
  expect(resolve()).toMatchObject({ ok: true, post: { url: "https://crepu.net/post/100" } });
  expect(textAt(document, 0, 0)).toBeNull();
});

it("表示名は、ID のすぐ上の文字", () => {
  document.body.innerHTML = item(0, "本文");
  at('[data-body="0"]');
  expect(nameAt(document, 0, 0)).toBe("名前");
  document.querySelector("p")!.remove();
  expect(nameAt(document, 0, 0)).toBeNull();
});
