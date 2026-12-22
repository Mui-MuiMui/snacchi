// @vitest-environment-options {"url":"https://chiact.net/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import type { ResolveResult } from "../protocol";
import { install } from "./index";
import { newItems, refresh } from "./new-items";
import { layout } from "../common/layout-stub";
import { resolveAt } from "./resolve";

const UUID = "7da4604e-c43d-4c62-8e09-03736dd3e88c";
const cdn = (post: number, media: number, kind: string) =>
  `https://cdn.private.chiact.net/posts/${post}/media/${media}/${kind}/abc123?v=1&Expires=2&KeyName=k&Signature=s`;

// Chiact の構造をまねた合成データ。画像の上に保護用の透明画像が重なる
const guard = `<img data-testid="image-save-guard-overlay" aria-hidden="true" src="/images/protected_image.png">`;
const imgBtn = (post: number, media: number, kind = "thumbnail_timeline_960") =>
  `<button aria-label="画像を表示"><img src="${cdn(post, media, kind)}">${guard}</button>`;
const article = (uuid: string, inner: string, author = "さんぷる") =>
  `<article data-signed-image-post-uuid="${uuid}" data-post-id="1">${inner}
   <div data-testid="feed-card-author"><button aria-label="${author}のプロフィールを表示"></button></div></article>`;

function at(el: Element | null) {
  document.elementFromPoint = () => el;
}
const fixture = (name: string): ResolveResult =>
  JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.pushState({}, "", "/home");
});

describe("resolveAt", () => {
  it("フィードの投稿の画像：投稿 URL と画像を返し、座標の下の画像を hit にする", () => {
    document.body.innerHTML = article(UUID, imgBtn(10, 20) + imgBtn(10, 21));
    const second = document.querySelectorAll("button img")[2]!; // 2 枚目の画像（0 は 1 枚目、1 は保護画像）
    at(second);
    const r = resolveAt(document, 0, 0);
    expect(r).toMatchObject({
      ok: true,
      hit: 1,
      post: { site: "chiact", postId: UUID, account: "chiact", url: `https://chiact.net/posts/${UUID}` },
    });
    if (r.ok) expect(r.post.media.map((m) => m.mediaId)).toEqual(["20", "21"]);
  });

  it("保護用の透明画像の上でも画像を当てる", () => {
    document.body.innerHTML = article(UUID, imgBtn(10, 20));
    at(document.querySelector('[data-testid="image-save-guard-overlay"]'));
    expect(resolveAt(document, 0, 0)).toMatchObject({ ok: true, hit: 0 });
  });

  it("画像以外の場所では hit が null で、投稿 URL は返す", () => {
    document.body.innerHTML = article(UUID, imgBtn(10, 20) + `<p id="t">text</p>`);
    at(document.getElementById("t"));
    expect(resolveAt(document, 0, 0)).toMatchObject({ ok: true, hit: null });
  });

  it("詳細ページ /posts/<uuid> では URL から投稿を決める", () => {
    window.history.pushState({}, "", `/posts/${UUID}`);
    document.body.innerHTML = `<main><div id="v">${imgBtn(10, 20, "original")}</div></main>`;
    at(document.getElementById("v"));
    const r = resolveAt(document, 0, 0);
    expect(r).toMatchObject({ ok: true, post: { postId: UUID, account: "chiact" } });
  });

  it("モーダル /home?post=<uuid> でも投稿を決められる", () => {
    window.history.pushState({}, "", `/home?post=${UUID}`);
    document.body.innerHTML = `<div id="v">${imgBtn(10, 20, "original")}</div>`;
    at(document.getElementById("v"));
    expect(resolveAt(document, 0, 0)).toMatchObject({ ok: true, post: { url: `https://chiact.net/posts/${UUID}` } });
  });

  it("投稿でない場所と、CDN 以外の画像は no_post / 画像なし", () => {
    document.body.innerHTML = `<div id="a"></div>`;
    at(document.getElementById("a"));
    expect(resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "no_post" });
    document.body.innerHTML = article(UUID, `<img src="https://a.storyblok.com/x.png">`);
    at(document.querySelector("article"));
    const r = resolveAt(document, 0, 0);
    expect(r.ok && r.post.media).toEqual([]);
  });

  it("見本データ chiact-image.json と同じ形を返す", () => {
    const f = fixture("chiact-image");
    expect(f.ok && f.post.site).toBe("chiact");
  });
});

describe("newItems / refresh", () => {
  beforeEach(() => layout());
  it("新着の部品がなければ 0 と reload", () => {
    expect(newItems(document)).toBe(0);
    expect(refresh(document)).toBe("reload");
  });
  it("部品があれば件数を読み、押す", () => {
    document.body.innerHTML = `<button id="p">3件の新着</button>`;
    let clicked = 0;
    document.getElementById("p")!.addEventListener("click", () => clicked++);
    expect(newItems(document)).toBe(3);
    expect(refresh(document)).toBe("done");
    expect(clicked).toBe(1);
  });
});

describe("install", () => {
  it("約束の形で置かれ、右クリックの取り返しが効く", () => {
    install(window);
    const api = (window as unknown as { __snacchi: { site: string } }).__snacchi;
    expect(api.site).toBe("chiact");
    let reached = false;
    document.body.addEventListener("contextmenu", () => (reached = true));
    document.body.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
    expect(reached).toBe(false);
  });
});
