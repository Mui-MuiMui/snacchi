// @vitest-environment-options {"url":"https://bsky.app/"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import type { AdapterApi, ResolveResult } from "../protocol";
import { install } from "./index";
import { likeRule } from "./likes";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

// Bluesky の応答と画面の構造をまねた合成データ
const DID = "did:plc:sample000000000000000001";
const OTHER = "did:plc:sample000000000000000002";
const blob = (cid: string, mimeType = "image/jpeg") => ({ $type: "blob", ref: { $link: cid }, mimeType, size: 1 });
const images = (...blobs: object[]) => ({ $type: "app.bsky.embed.images", images: blobs.map((image) => ({ alt: "", image })) });
const video = (cid: string) => ({ $type: "app.bsky.embed.video", video: blob(cid, "video/mp4") });
const view = (rkey: string, embed?: object, over: object = {}, did = DID, handle = "sample.example.com") => ({
  uri: `at://${did}/app.bsky.feed.post/${rkey}`,
  author: { did, handle },
  record: { $type: "app.bsky.feed.post", text: "本文", embed, ...over },
});
const store = (...posts: object[]): PostStore => {
  const s = new PostStore();
  s.ingest(JSON.stringify({ feed: posts.map((post) => ({ post })) }));
  return s;
};

const thumb = (cid: string, did = DID, kind = "feed_thumbnail") => `<button><img id="${cid}" src="https://cdn.bsky.app/img/${kind}/plain/${did}/${cid}"></button>`;
const time = (rkey: string, name = "sample.example.com") => `<a href="/profile/${name}/post/${rkey}" role="link" data-tooltip="2026年12月26日"><span id="time">1日</span></a>`;
const item = (rkey: string, inner: string) =>
  `<div role="link" data-testid="feedItem-by-sample.example.com"><a role="link" href="/profile/sample.example.com"><img id="icon" src="https://cdn.bsky.app/img/avatar_thumbnail/plain/${DID}/icon"></a>
   ${time(rkey)}<div data-testid="postText" data-word-wrap="1"><span id="text">画面の本文</span></div>${inner}</div>`;
const quote = (inner: string) => `<div role="link" aria-label="Post by other.example.com"><div data-word-wrap="1" id="quoted">引用の本文</div>${inner}</div>`;

const at = (id: string): void => {
  document.elementFromPoint = () => document.getElementById(id);
};
const fixture = (name: string): ResolveResult =>
  JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.pushState({}, "", "/");
});

describe("PostStore", () => {
  const media = (embed: object) => store(view("a", embed)).get("sample.example.com", "a")?.media;

  it("画像は、投稿されたファイルと、取れないときの同じ形式のもの。5 枚以上の形も読む", () => {
    const original = "https://bsky.social/xrpc/com.atproto.sync.getBlob?did=";
    const resized = `https://cdn.bsky.app/img/feed_fullsize/plain/${DID}`;
    expect(media(images(blob("bafya"), blob("bafyb", "image/png"), blob("bafyc", "image/heic")))).toEqual([
      { kind: "image", mediaId: "bafya", ext: "jpg", url: `${original}${DID}&cid=bafya`, fallbackUrl: `${resized}/bafya@jpeg` },
      { kind: "image", mediaId: "bafyb", ext: "png", url: `${original}${DID}&cid=bafyb`, fallbackUrl: `${resized}/bafyb@png` },
      { kind: "image", mediaId: "bafyc", ext: "jpg", url: `${resized}/bafyc@jpeg` },
    ]);
    expect(media({ $type: "app.bsky.embed.gallery", items: ["a", "b", "c", "d", "e"].map((c) => ({ image: blob(c) })) })).toHaveLength(5);
  });

  it("動画は、投稿された mp4 そのもの", () => {
    expect(media(video("bafyv"))).toEqual([
      { kind: "video", mediaId: "bafyv", ext: "mp4", url: `https://bsky.social/xrpc/com.atproto.sync.getBlob?did=${DID}&cid=bafyv` },
    ]);
  });

  it("引用と一緒の画像は自分のもの。引用された投稿は、別の投稿として覚える", () => {
    const s = store({
      ...view("a", { $type: "app.bsky.embed.recordWithMedia", media: images(blob("mine")), record: {} }),
      embed: { record: { record: { ...view("b", undefined, {}, OTHER, "other.example.com"), record: undefined, value: { text: "引用", embed: images(blob("theirs")) } } } },
    });
    expect(s.get(DID, "a")?.media.map((m) => m.mediaId)).toEqual(["mine"]);
    expect(s.get("other.example.com", "b")).toMatchObject({ text: "引用", media: [{ mediaId: "theirs" }] });
  });

  it("短く見せているリンクは元の URL に戻す。自分で付けた文字のリンクはそのまま", () => {
    const text = "絵 example.com/ab... と ここ";
    const bytes = (s: string) => new TextEncoder().encode(s).length;
    const facet = (word: string, uri: string) => {
      const byteStart = bytes(text.slice(0, text.indexOf(word)));
      return { index: { byteStart, byteEnd: byteStart + bytes(word) }, features: [{ uri }] };
    };
    const s = store(view("a", undefined, { text, facets: [facet("ここ", "https://example.com/z"), facet("example.com/ab...", "https://example.com/abcdef")] }));
    expect(s.get(DID, "a")?.text).toBe("絵 https://example.com/abcdef と ここ");
  });

  it("壊れた JSON、知らない形、使えなくなった名前", () => {
    const s = store(view("a", { video: { ref: { $link: "../x" } } }, {}, DID, "handle.invalid"), view("b", images({}, blob("A/B"))));
    s.ingest("{ not");
    expect(s.get(DID, "a")).toMatchObject({ handle: null, media: [] });
    expect(s.get(DID, "b")?.media).toEqual([]);
  });
});

describe("resolveAt", () => {
  it("一覧の投稿：画像の上なら hit、ほかの場所なら null", () => {
    document.body.innerHTML = item("a", thumb("bafya") + thumb("bafyb"));
    const s = store(view("a", images(blob("bafya"), blob("bafyb"))));
    at("bafyb");
    expect(resolveAt(document, s, 0, 0)).toEqual(fixture("bluesky-image"));
    for (const id of ["text", "time", "icon"]) {
      at(id);
      expect(resolveAt(document, s, 0, 0)).toMatchObject({ ok: true, hit: null, post: { postId: "a" } });
    }
  });

  it("動画", () => {
    document.body.innerHTML = item("v", `<video id="movie"></video>`);
    at("movie");
    expect(resolveAt(document, store(view("v", video("bafyv"))), 0, 0)).toEqual(fixture("bluesky-video"));
  });

  it("引用の上では、引用した側の投稿。引用の画像は混ぜない", () => {
    document.body.innerHTML = item("a", thumb("mine") + quote(thumb("theirs", OTHER)));
    for (const s of [new PostStore(), store(view("a", images(blob("mine"))))]) {
      at("theirs");
      const r = resolveAt(document, s, 0, 0);
      expect(r).toMatchObject({ ok: true, hit: null, post: { postId: "a" } });
      expect(r.ok && r.post.media.map((m) => m.mediaId)).toEqual(["mine"]);
    }
  });

  it("投稿のページ：主役の投稿はページの URL、返信は日時のリンクから決める", () => {
    window.history.pushState({}, "", `/profile/${DID}/post/main`);
    document.body.innerHTML =
      `<div data-testid="postThreadItem-by-sample.example.com"><div data-word-wrap="1" id="main">主役</div></div>` +
      `<div role="link" data-testid="postThreadItem-by-other.example.com">${time("reply", "other.example.com")}<p id="reply">返信</p></div>`;
    at("main");
    expect(resolveAt(document, store(view("main")), 0, 0)).toMatchObject({ post: { postId: "main", url: "https://bsky.app/profile/sample.example.com/post/main" } });
    // 応答を読めていなくても、URL は返す
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ post: { account: DID.replaceAll(":", "_"), url: `https://bsky.app/profile/${DID}/post/main` } });
    expect(textAt(document, new PostStore(), 0, 0)).toBe("主役");
    at("reply");
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ post: { postId: "reply", account: "other.example.com" } });
  });

  it("通知の中の投稿（印のない箱）", () => {
    document.body.innerHTML = `<div role="link">${time("n")}<p id="n">返信</p></div>`;
    at("n");
    expect(resolveAt(document, new PostStore(), 0, 0)).toMatchObject({ ok: true, post: { postId: "n" } });
  });

  it("大きく開いた画像は、画像から投稿を決める", () => {
    document.body.innerHTML = item("a", "") + `<div role="dialog"><p id="alt">説明</p>${thumb("bafyb", DID, "feed_fullsize")}</div>`;
    const s = store(view("a", images(blob("bafya"), blob("bafyb"))));
    at("bafyb");
    expect(resolveAt(document, s, 0, 0)).toMatchObject({ ok: true, hit: 1, post: { postId: "a" } });
    expect(resolveAt(document, new PostStore(), 0, 0)).toEqual({ ok: false, reason: "no_post" });
    at("alt");
    expect(resolveAt(document, s, 0, 0)).toEqual({ ok: false, reason: "no_post" });
  });

  it("投稿のない場所", () => {
    document.body.innerHTML = `<a role="link" href="/search" id="nav">検索</a>`;
    at("nav");
    expect(resolveAt(document, new PostStore(), 0, 0)).toEqual({ ok: false, reason: "no_post" });
  });
});

describe("textAt", () => {
  it("応答の全文を優先し、なければ画面の文字。引用の本文は混ぜない", () => {
    document.body.innerHTML = item("a", quote(""));
    at("quoted");
    expect(textAt(document, store(view("a")), 0, 0)).toBe("本文");
    expect(textAt(document, new PostStore(), 0, 0)).toBe("画面の本文");
    expect(textAt(document, store(view("a", undefined, { text: "" })), 0, 0)).toBeNull();
  });
});

describe("thumbAt", () => {
  const thumbOf = (inner: string): string | null => {
    document.body.innerHTML = item("a", `<i id="in"></i>${inner}`);
    at("in");
    return thumbAt(document, new PostStore(), 0, 0);
  };

  it("画面に出ている 1 枚目の画像。引用の画像は数えない", () => {
    expect(thumbOf(quote(thumb("bafyq", OTHER)) + thumb("bafya") + thumb("bafyb"))).toBe(`https://cdn.bsky.app/img/feed_thumbnail/plain/${DID}/bafya`);
    expect(thumbOf(quote(thumb("bafyq", OTHER)))).toBeNull();
  });

  it("動画は、後ろの箱の背景にある表紙", () => {
    const url = "https://video.bsky.app/watch/did%3Aplc%3Aabc/bafyv/thumbnail.jpg";
    expect(thumbOf(`<div style='background-image: url("${url}")'><video src="blob:https://bsky.app/1"></video></div>`)).toBe(url);
  });
});

describe("install", () => {
  const api = (): AdapterApi => {
    const w = window as unknown as { __snacchi?: AdapterApi };
    delete w.__snacchi;
    install(window);
    return w.__snacchi!;
  };

  it("通知の数字を数え、隠れたページにも見えていると伝える", () => {
    document.body.innerHTML = '<a href="/notifications" aria-label="Notifications"><div>30+</div></a>';
    expect(api().newItems()).toBe(30);
    expect([document.visibilityState, document.hidden]).toEqual(["visible", false]);
  });

  it("下のナビの、リンクではない通知のボタンの数字も数える", () => {
    document.body.innerHTML = '<nav role="navigation"><div aria-label="Messages" role="link"><div>7</div></div><div aria-label="Notifications" role="link"><svg></svg><div aria-label="1 unread item"><div>1</div></div></div></nav>';
    expect(api().newItems()).toBe(1);
  });

  it("投稿を開いている間は更新しない", () => {
    at("none");
    const a = api();
    expect(a.refresh()).toBe("reload");
    window.history.pushState({}, "", "/profile/sample.example.com/post/a");
    expect(a.refresh()).toBe("busy");
  });
});

describe("いいね", () => {
  // 輪郭だけのハートと、塗りつぶしのハート（どちらも頭と終わりだけ）
  const outline = "M16.734 5.091c-1.238-.276Zm4.777 1.812c1.604 4-.494 9.69Z";
  const filled = "M12.489 21.372c8.528-4.78 10.626-10.47 9.022-14.47Z";
  const like = (d: string) => `<button data-testid="likeBtn" aria-pressed="true"><div><svg><path id="heart" d="${d}"></path></svg></div></button>`;

  it("塗りつぶしのハートなら付いていて、投稿のメディアが分かる", () => {
    const rule = likeRule(document, store(view("a", images(blob("bafya"), blob("bafyb")))));
    document.body.innerHTML = item("a", quote(thumb("bafyq", OTHER)) + like(outline));
    let target: Element | null = null;
    window.addEventListener("click", (e) => (target = rule.target(e)), { capture: true, once: true });
    document.getElementById("heart")!.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(target).toBe(document.querySelector("button[data-testid=likeBtn]"));
    expect(rule.isLiked(target!)).toBe(false);
    expect(rule.post(target!)).toMatchObject({ ok: true, post: { postId: "a", media: [{ mediaId: "bafya" }, { mediaId: "bafyb" }] } });
    document.getElementById("heart")!.setAttribute("d", filled);
    expect(rule.isLiked(target!)).toBe(true);
  });
});

it("表示名。付けていない人は null", () => {
  document.body.innerHTML = item("a", "");
  at("text");
  const name = (displayName: unknown) => {
    const v = view("a");
    return nameAt(document, store({ ...v, author: { ...v.author, displayName } }), 0, 0);
  };
  expect(name("さんぷる")).toBe("さんぷる");
  expect(name("")).toBeNull();
  expect(name(undefined)).toBeNull();
});
