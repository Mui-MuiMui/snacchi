// @vitest-environment-options {"url":"https://mixi.social/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import { layout } from "../common/layout-stub";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";

// 投稿のページの構造をまねた合成データ
const A = "00000000-0000-4000-8000-00000000000a";
const B = "00000000-0000-4000-8000-00000000000b";
const image = (n: string, size = "s"): string => `https://media.mixi.social/images/00000000-0000-4000-8000-0000000000ff/${size}/00000000-0000-4000-8000-0000000000${n}`;
const picture = (n: string): string => `<div data-large-image-url="${image(n, "l")}"><div id="over-${n}"></div><img id="image-${n}" src="${image(n)}"></div>`;
const post = (id: string, user: string, inner = "") => `<div><div>
  <a href="/@reposter">リポストした人</a>
  <a href="/@${user}"><img src="https://media.mixi.social/avatars/1/icons/2"></a>
  <div><a href="/@${user}"><span id="name-${user}">名前</span></a><form><input type="hidden" name="postId" value="${id}"></form></div>
  <div><p id="text-${user}">${user} の<br>本文</p></div>${inner}
  </div><div><form><input type="hidden" name="postId" value="${id}"><button id="like-${user}">いいねする</button></form></div></div>`;

const at = (id: string): void => {
  document.elementFromPoint = () => document.getElementById(id);
};
const fixture = (name: string): ResolveResult =>
  JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.pushState({}, "", "/home");
});

describe("resolveAt", () => {
  it("一覧のどこに触れても、その投稿になる", () => {
    document.body.innerHTML = `<main id="list">${post(A, "alice")}${post(B, "bob")}</main>`;
    for (const part of ["text", "name", "like"]) {
      at(`${part}-alice`);
      expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-post"));
      expect(textAt(document, 0, 0)).toBe("alice の\n本文");
    }
    at("text-bob");
    expect(resolveAt(document, 0, 0)).toMatchObject({ post: { postId: B, account: "bob" } });
  });

  it("投稿と投稿の間、投稿のない場所、大きく開いた画像の上では、投稿なし", () => {
    document.body.innerHTML = `<main id="list">${post(A, "alice")}${post(B, "bob")}</main><section role="dialog"><img id="big"></section>`;
    for (const id of ["list", "big"]) {
      at(id);
      expect(resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "no_post" });
      expect(textAt(document, 0, 0)).toBeNull();
    }
  });

  it("画像の上なら hit。重なった箱の上でも当てる。画像の外なら null", () => {
    document.body.innerHTML = `<main>${post(A, "alice", `<div>${picture("01")}${picture("02")}</div>`)}${post(B, "bob", picture("03"))}</main>`;
    for (const id of ["image-02", "over-02"]) {
      at(id);
      expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-image"));
    }
    at("text-alice");
    expect(resolveAt(document, 0, 0)).toMatchObject({ hit: null, post: { postId: A, media: [{ index: 0 }, { index: 1 }] } });
    expect(thumbAt(document, 0, 0)).toBe(image("01"));
  });

  it("大きく開いた画像の上では、後ろの同じ画像の投稿。見えていない隣の画像は数えない", () => {
    const viewer = (n: string) => `<section role="dialog"><div id="veil"></div><ul><li aria-hidden="true"><img src="${image("01", "l")}"></li><li aria-hidden="false"><img src="${image(n, "l")}"></li></ul></section>`;
    document.body.innerHTML = `<main>${post(A, "alice", picture("01") + picture("02"))}${post(B, "bob")}</main>${viewer("02")}`;
    at("veil");
    expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-image"));
    expect(textAt(document, 0, 0)).toBe("alice の\n本文");
    document.querySelector("section")!.outerHTML = viewer("09");
    at("veil");
    expect(resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "no_post" });
  });

  it("動画はプレイリストを渡す。再生前の画像と video は 1 つに数える", () => {
    const base = "https://media.mixi.social/videos/00000000-0000-4000-8000-0000000000ff/v/00000000-0000-4000-8000-000000000005";
    for (const src of [`src="${base}/playlist.m3u8"`, 'src="blob:https://mixi.social/1"']) {
      document.body.innerHTML = post(A, "alice", `<div><img src="${base}/preview"><video id="movie" poster="${base}/preview" ${src}></video></div>${picture("01")}`);
      at("movie");
      expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-video"));
      expect(thumbAt(document, 0, 0)).toBe(`${base}/preview`);
    }
  });

  it("引用された投稿の画像は混ぜない", () => {
    document.body.innerHTML = post(A, "alice", `${picture("01")}<div><a href="/@bob/posts/${B}">引用</a>${picture("03")}</div>`);
    at("text-alice");
    const r = resolveAt(document, 0, 0);
    expect(r.ok && r.post.media.map((m) => m.mediaId)).toEqual(["00000000-0000-4000-8000-000000000001"]);
  });

  it("フォームがなければ、投稿へのリンクから決める", () => {
    document.body.innerHTML = `<div><a href="/@alice/posts/${A}">1 時間</a><p id="t">本文</p></div><div><a href="/@bob/posts/${B}">2 時間</a></div>`;
    at("t");
    expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-post"));
    expect(textAt(document, 0, 0)).toBe("本文");
  });

  it("投稿者が分からなければ、情報不足として知らせる", () => {
    document.body.innerHTML = `<div><p id="t">本文</p><input name="postId" value="${A}"></div>`;
    at("t");
    expect(resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "data_missing" });
    window.history.pushState({}, "", `/@alice/posts/${A}`);
    expect(resolveAt(document, 0, 0)).toEqual(fixture("mixi2-post"));
  });
});

describe("install", () => {
  let api: AdapterApi;
  beforeEach(() => {
    const w = window as unknown as { __snacchi?: AdapterApi };
    layout();
    document.elementFromPoint = () => document.body.firstElementChild;
    delete w.__snacchi;
    install(window);
    api = w.__snacchi!;
  });

  it("新着は数えない", () => expect(api.newItems()).toBe(0));

  it("投稿を開いている間と、書きかけの文がある間は、更新しない", () => {
    expect(api.refresh()).toBe("reload");
    window.history.pushState({}, "", `/@alice/posts/${A}`);
    expect(api.refresh()).toBe("busy");
    window.history.pushState({}, "", "/home");
    document.body.innerHTML = "<textarea></textarea>";
    const field = document.querySelector("textarea")!;
    field.value = "書きかけ";
    field.dispatchEvent(new InputEvent("input", { bubbles: true, composed: true }));
    expect(api.hasDraft()).toBe(true);
    expect(api.refresh()).toBe("busy");
  });
});

it("表示名は、投稿者へのリンクのうち、ID だけではない文字", () => {
  const link = (inner: string) => `<a href="/@alice">${inner}</a>`;
  document.body.innerHTML = `<main>${post(A, "alice")}${post(B, "bob")}</main>`;
  at("text-alice");
  expect(nameAt(document, 0, 0)).toBe("名前");
  document.getElementById("name-alice")!.parentElement!.outerHTML = link("@alice") + link("ありす <span>@alice</span>");
  expect(nameAt(document, 0, 0)).toBe("ありす");
});
