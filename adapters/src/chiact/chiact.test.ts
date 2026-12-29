// @vitest-environment-options {"url":"https://chiact.net/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import type { ResolveResult } from "../protocol";
import { install } from "./index";
import { likeRule } from "./likes";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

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
    const r = resolveAt(document, new PostStore(), 0, 0);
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
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ ok: true, hit: 0 });
  });

  it("画像以外の場所では hit が null で、投稿 URL は返す", () => {
    document.body.innerHTML = article(UUID, imgBtn(10, 20) + `<p id="t">text</p>`);
    at(document.getElementById("t"));
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ ok: true, hit: null });
  });

  it("詳細ページ /posts/<uuid> では URL から投稿を決める", () => {
    window.history.pushState({}, "", `/posts/${UUID}`);
    document.body.innerHTML = `<main><div id="v">${imgBtn(10, 20, "original")}</div></main>`;
    at(document.getElementById("v"));
    const r = resolveAt(document, new PostStore(), 0, 0);
    expect(r).toMatchObject({ ok: true, post: { postId: UUID, account: "chiact" } });
  });

  it("モーダル /home?post=<uuid> でも投稿を決められる", () => {
    window.history.pushState({}, "", `/home?post=${UUID}`);
    document.body.innerHTML = `<div id="v">${imgBtn(10, 20, "original")}</div>`;
    at(document.getElementById("v"));
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ ok: true, post: { url: `https://chiact.net/posts/${UUID}` } });
  });

  it("投稿でない場所と、CDN 以外の画像は no_post / 画像なし", () => {
    document.body.innerHTML = `<div id="a"></div>`;
    at(document.getElementById("a"));
    expect(resolveAt(document, new PostStore(), 0, 0)).toEqual({ ok: false, reason: "no_post" });
    document.body.innerHTML = article(UUID, `<img src="https://a.storyblok.com/x.png">`);
    at(document.querySelector("article"));
    const r = resolveAt(document, new PostStore(), 0, 0);
    expect(r.ok && r.post.media).toEqual([]);
  });

  it("見本データ chiact-image.json と同じ形を返す", () => {
    const f = fixture("chiact-image");
    expect(f.ok && f.post.site).toBe("chiact");
  });
});

describe("textAt", () => {
  const caption = "一行目\n二行目";
  const body = '<section><p><span>画面の本文</span> <button>続きを読む</button></p></section>';

  it("一覧の応答にある全文を返し、なければ画面から読む", () => {
    const s = new PostStore();
    document.body.innerHTML = article(UUID, body);
    at(document.querySelector("p"));
    expect(textAt(document, s, 0, 0)).toBe("画面の本文");
    s.ingest(JSON.stringify({ data: [{ uuid: UUID, caption }] }));
    expect(textAt(document, s, 0, 0)).toBe(caption);
  });

  it("投稿ページでは埋め込みの全文を返す。取れなければ null", () => {
    const s = new PostStore();
    window.history.pushState({}, "", `/posts/${UUID}`);
    document.body.innerHTML = `<div id="v"></div>`;
    at(document.getElementById("v"));
    expect(textAt(document, s, 0, 0)).toBeNull();
    s.ingest(`8:${JSON.stringify({ post: { postUuid: UUID, caption } })}\n`);
    expect(textAt(document, s, 0, 0)).toBe(caption);
  });
});

describe("thumbAt", () => {
  it("画面に出ている 1 枚目の画像。保護用の透明画像は数えない", () => {
    document.body.innerHTML = article(UUID, `<p>x</p>${guard}${imgBtn(10, 20)}${imgBtn(10, 21)}`);
    at(document.querySelector("p"));
    expect(thumbAt(document, 0, 0)).toBe(cdn(10, 20, "thumbnail_timeline_960"));
  });
});

describe("PostStore", () => {
  const original = cdn(10, 20, "original");
  // 一覧の API と、投稿ページに埋め込まれた Next.js のデータの構造をまねたもの
  const list = (user: unknown) => JSON.stringify({ data: [{ id: 10, uuid: UUID, user, medias: [{ url: cdn(10, 20, "thumbnail_timeline_960") }] }] });
  const flight = '1:"$Sreact.fragment"\n2:I[1,[],"x"]\n' +
    `9:["$","$L2f",null,{"post":{"postUuid":"${UUID}","author":{"id":1,"userName":"sample_01"},"images":[{"orderNo":0,"srcoriginal":"${original}"}]}}]\n`;

  it("一覧の応答から投稿者の ID を読み、保存に使う", () => {
    const s = new PostStore();
    s.ingest(list({ id: 1, user_name: "sample_01", user_display_name: "さんぷる" }));
    document.body.innerHTML = article(UUID, imgBtn(10, 20));
    at(document.querySelector("button img"));
    expect(resolveAt(document, s, 0, 0)).toMatchObject({ ok: true, post: { account: "sample_01", media: [{ mediaId: "20", url: cdn(10, 20, "thumbnail_timeline_960") }] } });
  });

  it("投稿ページの埋め込みから、ID と元のサイズの画像を読む", () => {
    const s = new PostStore();
    s.ingest(flight);
    window.history.pushState({}, "", `/posts/${UUID}`);
    document.body.innerHTML = `<div id="v">${imgBtn(10, 20)}</div>`;
    at(document.getElementById("v"));
    expect(resolveAt(document, s, 0, 0)).toMatchObject({ ok: true, post: { account: "sample_01", media: [{ mediaId: "20", url: original }] } });
  });

  it("使えない ID、別のホストの画像、壊れたデータは捨てる", () => {
    const s = new PostStore();
    for (const name of ["../x", "名前", "", 5, null]) s.ingest(list({ user_name: name }));
    s.ingest(JSON.stringify({ srcoriginal: "https://evil.example/posts/10/media/20/original/a" }));
    s.ingest("{broken");
    expect(s.account(UUID)).toBeUndefined();
    expect(s.original("20")).toBeUndefined();
  });
});

describe("install", () => {
  it("約束の形で置かれ、右クリックの取り返しが効く", () => {
    window.history.pushState({}, "", "/home");
    at(document.body);
    install(window);
    const api = (window as unknown as { __snacchi: { site: string; newItems(): number | null; refresh(): string } }).__snacchi;
    expect(api.site).toBe("chiact");
    expect(api.newItems()).toBeNull();
    const posts = (...ids: number[]) => ids.map((id) => `<article data-post-id="${id}"></article>`).join("");
    document.body.innerHTML = posts(5, 3, 9);
    expect(api.newItems()).toBe(0); // 最初に見た一覧が基準
    expect(api.refresh()).toBe("reload");
    document.body.innerHTML = posts(4, 11, 9, 10); // 古い投稿（4）が混ざっても数えない
    expect(api.newItems()).toBe(2);
    window.history.pushState({}, "", `/home?post=${UUID}`); // 画像を開いている間は見送る
    expect(api.refresh()).toBe("busy");
    window.history.pushState({}, "", "/home");
    expect(api.refresh()).toBe("reload");
    let reached = false;
    document.body.addEventListener("contextmenu", () => (reached = true));
    document.body.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
    expect(reached).toBe(false);
  });
});

describe("リアクション（いいね）", () => {
  const other = "0c597d33-e9db-4d79-9dd4-9053a04d772d";
  const stamp = (id: number, on = false) => `<button data-stamp-id="${id}" aria-pressed="${on}"><span>${id}</span></button>`;
  const more = `<button id="more"><span>＋</span></button>`;
  const posts = (...ids: number[]) =>
    JSON.stringify({ data: [{ uuid: UUID, user: { user_name: "sample_01" }, medias: ids.map((id) => ({ media_type: "image", url: cdn(10, id, "thumbnail_timeline_960") })) }] });

  function setup() {
    const store = new PostStore();
    store.ingest(posts(20, 21, 22));
    const rule = likeRule(document, store, () => {});
    const click = (selector: string): Element | null => {
      let target: Element | null = null;
      window.addEventListener("click", (e) => (target = rule.target(e)), { capture: true, once: true });
      document.querySelector(selector)!.dispatchEvent(new MouseEvent("click", { bubbles: true }));
      return target;
    };
    const mediaOf = (target: Element) => {
      const r = rule.post(target);
      return r.ok && r.post.postId === UUID ? r.post.media.map((m) => m.mediaId) : null;
    };
    return { rule, click, mediaOf };
  }

  it("一覧：まだ読み込まれていない画像も含めて、投稿のすべての画像が分かる", () => {
    const { rule, click, mediaOf } = setup();
    document.body.innerHTML = article(UUID, imgBtn(10, 20) + stamp(1) + more);
    const target = click("[data-stamp-id] span")!;
    expect(rule.isLiked(target)).toBe(false);
    expect(mediaOf(target)).toEqual(["20", "21", "22"]);
    document.querySelector("[data-stamp-id]")!.setAttribute("aria-pressed", "true");
    expect(rule.isLiked(target)).toBe(true);
  });

  it("「＋」から選んだリアクションは、投稿の列に加わったら付いたとみなす。ほかのボタンは数えない", () => {
    const { rule, click } = setup();
    document.body.innerHTML = article(UUID, imgBtn(10, 20) + stamp(1) + more);
    expect(click('[aria-label="画像を表示"]')).toBeNull();
    const target = click("#more span")!;
    document.getElementById("more")!.insertAdjacentHTML("beforebegin", stamp(2, true));
    expect(rule.isLiked(target)).toBe(true);
  });

  it("大きく開いた画面と投稿のページでも、後ろの一覧のほかの投稿は混ざらない", () => {
    const { click, mediaOf } = setup();
    window.history.pushState({}, "", `/home?post=${UUID}`);
    const viewer = `<div role="dialog" data-signed-image-post-uuid="${UUID}">${imgBtn(10, 20, "original")}${stamp(1)}</div>`;
    document.body.innerHTML = article(other, imgBtn(99, 98) + stamp(1, true)) + viewer;
    expect(mediaOf(click("[role=dialog] [data-stamp-id]")!)).toEqual(["20", "21", "22"]);
    window.history.pushState({}, "", `/posts/${UUID}`);
    document.body.innerHTML = `<main>${imgBtn(10, 20)}${stamp(1)}</main>`;
    expect(mediaOf(click("[data-stamp-id]")!)).toEqual(["20", "21", "22"]);
  });

  it("画面に出ている画像は、署名の新しい画面の URL を使う", () => {
    const { rule } = setup();
    document.body.innerHTML = article(UUID, imgBtn(10, 21, "original"));
    const r = rule.post(document.querySelector("article")!);
    expect(r.ok && r.post.media.map((m) => m.url.includes("/original/"))).toEqual([false, true, false]);
  });
});

it("表示名は、ページが受け取ったデータから読む", () => {
  document.body.innerHTML = article(UUID, `<p id="t">t</p>`);
  at(document.getElementById("t"));
  const name = (data: unknown) => {
    const s = new PostStore();
    s.ingest(JSON.stringify(data));
    return nameAt(document, s, 0, 0);
  };
  expect(name({ uuid: UUID, user: { user_name: "sample_01", user_display_name: "さん\nぷる " } })).toBe("さん ぷる");
  expect(name({ postUuid: UUID, author: { userName: "sample_01", displayName: "さんぷる" } })).toBe("さんぷる");
  expect(name({ uuid: UUID, user: { user_name: "sample_01", user_display_name: 5 } })).toBeNull();
});
