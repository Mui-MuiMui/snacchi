// @vitest-environment-options {"url":"https://mixi.social/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import { layout } from "../common/layout-stub";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { resolveAt, textAt } from "./resolve";

// 投稿のページの構造をまねた合成データ
const A = "00000000-0000-4000-8000-00000000000a";
const B = "00000000-0000-4000-8000-00000000000b";
const post = (id: string, user: string, inner = "") => `<div><div>
  <a href="/@reposter">リポストした人</a>
  <a href="/@${user}"><img src="https://media.mixi.social/avatars/1/icons/2"></a>
  <div><a href="/@${user}"><span id="name-${user}">名前</span></a><form><input type="hidden" name="postId" value="${id}"></form></div>
  <div><p id="text-${user}">${user} の<br>本文</p></div>${inner}
  <div data-large-image-url="https://media.mixi.social/images/1/l/3"><img id="image-${user}" src="https://media.mixi.social/images/1/s/3"></div>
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
  it("一覧のどこに触れても、その投稿になる。画像は渡さない", () => {
    document.body.innerHTML = `<main id="list">${post(A, "alice")}${post(B, "bob")}</main>`;
    for (const part of ["text", "image", "name", "like"]) {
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
