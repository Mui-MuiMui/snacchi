// @vitest-environment-options {"url":"https://www.threads.com/"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { likeRule } from "./likes";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

// Threads の応答と画面の構造をまねた合成データ
const CDN = "https://scontent-nrt1-1.cdninstagram.com/v/t51.82787-15";
const sizes = (name: string, ext = "jpg") => ({ candidates: [320, 1440, 640, 150].map((width) => ({ width, height: width, url: `${CDN}/${name}.${ext}?w=${width}` })) });
const movie = (name: string) => [{ type: 101, width: 720, url: `https://scontent-nrt1-1.cdninstagram.com/o1/v/t16/f2/m84/${name}.mp4?q=1` }];
const post = (code: string, over: object = {}) => ({ code, user: { username: "sample.name", full_name: "見本 太郎" }, caption: { text: "本文" }, image_versions2: { candidates: [] }, video_versions: null, carousel_media: null, ...over });
const store = (...posts: object[]): PostStore => {
  const s = new PostStore();
  s.ingest(JSON.stringify({ data: { edges: posts.map((p) => ({ node: { thread_items: [{ post: p }] } })) } }));
  return s;
};

const OUTLINE = "M16.5 2c-1.666 0-3zM12 20.876c-5.692z";
const FILLED = "M16.5 2c-1.666 0-3z";
const img = (id: string, code: string) => `<a href="/@sample.name/post/${code}/media"><picture><img id="${id}" src="${CDN}/${id}.jpg?w=640"></picture></a>`;
const video = (id: string) => `<div><img id="cover-${id}" src="${CDN}/${id}.jpg?w=640"><div><video src="https://scontent-nrt1-1.cdninstagram.com/o1/v/t16/f2/m84/${id}file.mp4"></video><div data-instancekey="1"><div id="play-${id}"></div></div></div></div>`;
const box = (code: string, inner = "", heart = OUTLINE, name = "sample.name") =>
  `<div data-pressable-container="true"><span dir="auto">ピン留め済み</span><a href="/@${name}"><img id="icon" src="${CDN}/icon.jpg"></a>
   <a href="/@${name}"><span dir="auto">${name}</span></a><span dir="auto"><a href="/@${name}/post/${code}"><time id="time-${code}">1日</time></a></span>
   <div><span dir="auto" id="text-${code}">画面の本文<div role="button">翻訳</div></span>${inner}</div>
   <div role="button" id="like-${code}"><svg><path d="${heart}"></path></svg></div></div>`;

const at = (id: string): void => void (document.elementFromPoint = () => document.getElementById(id));
const fixture = (name: string): ResolveResult => JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.pushState({}, "", "/");
});

describe("resolveAt", () => {
  const two = post("A1", { image_versions2: sizes("one"), carousel_media: [{ image_versions2: sizes("one") }, { image_versions2: sizes("two") }] });

  it("複数の画像：いちばん大きいもの。画像の上なら hit、ほかの場所なら null", () => {
    document.body.innerHTML = box("A1", img("one", "A1") + img("two", "A1"));
    at("two");
    expect(resolveAt(document, store(two), 0, 0)).toEqual(fixture("threads-image"));
    expect(thumbAt(document, store(two), 0, 0)).toBe(`${CDN}/one.jpg?w=320`);
    for (const id of ["text-A1", "icon", "time-A1"]) {
      at(id);
      expect(resolveAt(document, store(two), 0, 0)).toMatchObject({ hit: null, post: { postId: "A1", account: "sample.name" } });
    }
  });

  it("動画は mp4。表紙と、上に重なった再生ボタンでも hit", () => {
    document.body.innerHTML = box("V1", video("clip"));
    const s = store(post("V1", { image_versions2: sizes("clip"), video_versions: movie("clipfile") }));
    for (const id of ["cover-clip", "play-clip"]) {
      at(id);
      expect(resolveAt(document, s, 0, 0)).toEqual(fixture("threads-video"));
    }
    expect(thumbAt(document, s, 0, 0)).toBe(`${CDN}/clip.jpg?w=320`);
  });

  it("応答を読めていないときは、画面に出ている画像。引用の画像は混ぜない", () => {
    document.body.innerHTML = box("A1", img("one", "A1") + box("Q1", img("theirs", "Q1"), OUTLINE, "other"));
    at("one");
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ hit: 0, post: { postId: "A1", media: [{ mediaId: "one", ext: "jpg" }] } });
    expect(textAt(document, new PostStore(), 0, 0)).toBe("画面の本文");
    at("theirs");
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ hit: 0, post: { postId: "Q1", account: "other" } });
  });

  it("大きく開いた画像は、ページの URL から投稿を決める", () => {
    document.body.innerHTML = `<div role="dialog"><div role="dialog" data-pressable-container="true"><img id="big" src="${CDN}/two.jpg?w=1440"></div></div>`;
    at("big");
    expect(resolveAt(document, store(two), 0, 0)).toEqual({ ok: false, reason: "no_post" });
    window.history.pushState({}, "", "/@sample.name/post/A1/media");
    expect(resolveAt(document, store(two), 0, 0)).toEqual(fixture("threads-image"));
  });

  it("ページに書き込まれたデータも読む", () => {
    document.body.innerHTML = `<script type="application/json">${JSON.stringify({ require: [two] })}</script>${box("A1")}`;
    at("text-A1");
    const s = new PostStore();
    expect(resolveAt(document, s, 0, 0)).toMatchObject({ post: { media: [{ mediaId: "one" }, { mediaId: "two" }] } });
    expect(textAt(document, s, 0, 0)).toBe("本文");
    expect(nameAt(document, s, 0, 0)).toBe("見本 太郎");
  });
});

describe("PostStore", () => {
  it("形式は、配られるときの変換後のもの。知らないホストの画像は捨てる", () => {
    const one = (url: string) => store(post("A1", { image_versions2: { candidates: [{ width: 1, url }] } })).get("A1")?.media.map((m) => m.ext);
    expect(one(`${CDN}/a.heic?stp=dst-jpg_e35_tt6`)).toEqual(["jpg"]);
    expect(one(`${CDN}/a.webp?_nc_cat=1`)).toEqual(["webp"]);
    expect(one("https://cdninstagram.com.evil.example/a.jpg")).toEqual([]);
    expect(one("https://evilcdninstagram.com/a.jpg")).toEqual([]);
  });

  it("壊れた行があっても、ほかの行を読む", () => {
    const s = new PostStore();
    s.ingest(`{ not\n${JSON.stringify(post("A1"))}\n${JSON.stringify(post("../x"))}`);
    expect(s.get("A1")).toBeDefined();
    expect(s.get("../x")).toBeUndefined();
  });
});

describe("likeRule", () => {
  it("投稿のハートだけを見る。付いたかはハートの形で分かる", () => {
    document.body.innerHTML = `<div role="button" id="nav"><svg><path d="${OUTLINE}"></path></svg></div>` + box("A1", box("Q1", "", FILLED)) + box("A2", "", FILLED);
    const rule = likeRule(document, new PostStore());
    const press = (id: string) => {
      let target: Element | null = null;
      document.body.onclick = (e) => void (target = rule.target(e));
      document.getElementById(id)!.click();
      return target as Element | null;
    };
    expect(press("nav")).toBeNull();
    expect(rule.isLiked(press("like-A1")!)).toBe(false);
    expect(rule.isLiked(press("like-A2")!)).toBe(true);
    expect(rule.post(press("like-A1")!)).toMatchObject({ ok: true, post: { postId: "A1" } });
  });
});

describe("install", () => {
  it("サイトが取りに行った未読の通知の数を使う。通知を開いたら 0", async () => {
    window.fetch = vi.fn(async () => new Response(JSON.stringify({ data: { xdt_text_app_notification_badge: { total_count: 4 } } })));
    delete (window as { __snacchi?: unknown }).__snacchi; // 読み込んだときに一度入っている
    install(window);
    const a = (window as { __snacchi?: AdapterApi }).__snacchi!;
    expect(a.newItems()).toBeNull();
    await window.fetch("/api/other");
    await new Promise((r) => setTimeout(r));
    expect(a.newItems()).toBeNull();
    await window.fetch("/api/graphql");
    await new Promise((r) => setTimeout(r));
    expect(a.newItems()).toBe(4);
    window.history.pushState({}, "", "/activity");
    expect(a.newItems()).toBe(0);
  });
});
