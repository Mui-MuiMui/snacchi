// @vitest-environment-options {"url":"https://ch.dlsite.com/pommu/?tab=public"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { takeBackRightClick } from "../common/take-back-right-click";
import type { ResolveResult } from "../protocol";
import { hookNetwork } from "./hooks";
import { install } from "./index";
import { likeRule } from "./likes";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore, reviveNuxtData } from "./store";
import { Timeline } from "./timeline";

const fixture = (name: string): ResolveResult =>
  JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

document.elementFromPoint = () => null; // jsdom にはない

// Pommu の応答の構造をまねた合成データ
const PID = "a".repeat(64);
const PID2 = "b".repeat(64);
const IMG1 = "11111111-1111-4111-8111-111111111111";
const IMG2 = "22222222-2222-4222-8222-222222222222";
const imgUrl = (id: string, ext = "webp") => `https://ch.dlsite.com/pommu/images/${id}.${ext}`;
const entry = (postId: string, accountId: number, createdAt: string, ids: string[] = []) => ({
  user: { accountName: "表示名", accountId },
  post: { id: postId, createdAt, texts: "t", imageUrls: ids.map((i) => ({ url: imgUrl(i) })), quotedPostId: null },
});
const listBody = (...e: unknown[]) => JSON.stringify({ posts: e, nextCursor: "c", hasMorePages: true });

// 画面の構造をまねた HTML。投稿 ID が画面に出るのは画像の alt だけ
const item = (account: number, time: string, inner: string) =>
  `<div data-testid="post-timeline-item"><a data-testid="post-username-link" href="/pommu/profile/${account}">n</a>` +
  `<time datetime="${time}">1分前</time><div data-testid="post-text-content">本文</div>${inner}</div>`;
const grid = (postId: string, ids: string[]) =>
  `<ul>${ids.map((i) => `<li data-testid="post-image-grid-item"><button><img alt="${postId}の画像" src="${imgUrl(i)}"></button></li>`).join("")}</ul>`;

function at(el: Element | null) {
  document.elementFromPoint = () => el;
}
const q = (sel: string) => document.querySelector(sel);

describe("PostStore", () => {
  it("一覧と 1 件の応答から投稿・投稿者・画像を覚える", () => {
    const s = new PostStore();
    s.ingest(listBody(entry(PID, 1000001, "2026-01-01 10:00:00", [IMG1, IMG2]), entry(PID2, 1000002, "2026-01-01 10:01:00")));
    expect(s.get(PID)?.images.map((i) => i.mediaId)).toEqual([IMG1, IMG2]);
    expect(s.find("1000002", "2026-01-01 10:01:00")?.postId).toBe(PID2);
  });

  it("危ない形は捨てる（投稿 ID・画像のホスト・壊れた JSON）", () => {
    const s = new PostStore();
    s.ingest(listBody(entry("short", 1, "t")));
    s.ingest(JSON.stringify({ posts: [{ user: { accountId: 1 }, post: { id: PID, createdAt: "t", imageUrls: [{ url: "https://evil.example/pommu/images/x.webp" }, { url: "https://ch.dlsite.com/other/x.webp" }] } }] }));
    s.ingest("{not json");
    expect(s.get("short")).toBeUndefined();
    expect(s.get(PID)?.images).toEqual([]);
  });

  it("Nuxt の埋め込みデータ（重複を省いた配列）を戻して取り込む", () => {
    const data = [
      ["ShallowReactive", 1],
      { "timeline-posts": 2 },
      { posts: 3 },
      [4],
      { user: 5, post: 7 },
      { accountId: 6 },
      1000001,
      { id: 8, createdAt: 9, imageUrls: 10 },
      PID,
      "2026-01-01 10:00:00",
      [11],
      { url: 12 },
      imgUrl(IMG1),
    ];
    expect(JSON.stringify(reviveNuxtData(data))).toContain(PID);
    const s = new PostStore();
    s.ingestNuxtScript(JSON.stringify(data));
    expect(s.get(PID)).toMatchObject({ accountId: "1000001", images: [{ mediaId: IMG1, ext: "webp" }] });
  });
});

describe("resolveAt", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
    window.history.replaceState(null, "", "/pommu/?tab=public");
  });

  it("画像の上：見本（pommu-image）と同じ形で、押した画像の index を返す", () => {
    document.body.innerHTML = item(1000001, "2026-01-01 10:00:00", grid(PID, [IMG1, IMG2]));
    const store = new PostStore();
    store.ingest(listBody(entry(PID, 1000001, "2026-01-01 10:00:00", [IMG1, IMG2])));
    at(document.querySelectorAll("img")[1] ?? null);
    expect(resolveAt(document, store, 1, 1)).toEqual(fixture("pommu-image"));
  });

  it("応答を取れていなくても、画面の画像と alt の投稿 ID から返す", () => {
    document.body.innerHTML = item(1000001, "2026-01-01 10:00:00", grid(PID, [IMG1]));
    at(q('[data-testid="post-image-grid-item"] img'));
    const r = resolveAt(document, new PostStore(), 1, 1);
    expect(r).toMatchObject({ ok: true, hit: 0, post: { postId: PID, account: "1000001", media: [{ mediaId: IMG1 }] } });
  });

  it("本文だけの投稿：投稿者と日時から応答の投稿 ID を引く。hit は null", () => {
    document.body.innerHTML = item(1000002, "2026-01-01 10:01:00", "");
    const store = new PostStore();
    store.ingest(listBody(entry(PID2, 1000002, "2026-01-01 10:01:00")));
    at(q('[data-testid="post-text-content"]'));
    expect(resolveAt(document, store, 1, 1)).toMatchObject({
      ok: true,
      hit: null,
      post: { postId: PID2, account: "1000002", url: `https://ch.dlsite.com/pommu/posts/${PID2}`, media: [] },
    });
  });

  it("投稿 ID を決められないと data_missing", () => {
    document.body.innerHTML = item(1000002, "2026-01-01 10:01:00", "");
    at(q('[data-testid="post-text-content"]'));
    expect(resolveAt(document, new PostStore(), 1, 1)).toEqual({ ok: false, reason: "data_missing" });
  });

  it("引用された投稿の画像は、外側の投稿の画像として数えない", () => {
    document.body.innerHTML = item(
      1000001,
      "2026-01-01 10:00:00",
      grid(PID, [IMG1]) + `<div data-testid="post-quote-item">${grid(PID2, [IMG2])}</div>`,
    );
    at(q('[data-testid="post-quote-item"] img'));
    const r = resolveAt(document, new PostStore(), 1, 1);
    expect(r).toMatchObject({ ok: true, hit: null, post: { postId: PID, media: [{ mediaId: IMG1 }] } });
  });

  it("本文は、引用された投稿のものを混ぜない", () => {
    const quote = '<div data-testid="post-quote-item"><div data-testid="post-text-content">引用</div></div>';
    document.body.innerHTML = item(1000001, "2026-01-01 10:00:00", quote);
    at(q('[data-testid="post-quote-item"]'));
    expect(textAt(document, 1, 1)).toBe("本文");
    expect(thumbAt(document, 1, 1)).toBeNull();
    at(document.body);
    expect(textAt(document, 1, 1)).toBeNull();
  });

  it("投稿の詳細ページ：URL の投稿 ID を使う", () => {
    window.history.replaceState(null, "", `/pommu/posts/${PID}`);
    document.body.innerHTML =
      `<div data-testid="post-detail-view"><a data-testid="post-username-link" href="/pommu/profile/1000001">n</a>` +
      `<time datetime="2026-01-01 10:00:00">x</time><ul><li data-testid="post-image-grid-item"><img alt="x" src="${imgUrl(IMG1)}"></li></ul></div>`;
    at(q("img"));
    expect(resolveAt(document, new PostStore(), 1, 1)).toMatchObject({ ok: true, hit: 0, post: { postId: PID, account: "1000001" } });
    expect(thumbAt(document, 1, 1)).toBe(imgUrl(IMG1));
  });

  it("投稿の外は no_post（見本）", () => {
    document.body.innerHTML = "<p>x</p>";
    at(q("p"));
    expect(resolveAt(document, new PostStore(), 1, 1)).toEqual(fixture("no-post"));
  });
});

describe("install / 右クリックの取り返し", () => {
  it("window.__snacchi に約束の形で置かれ、二重に入れても同じもの。refresh は reload", () => {
    window.history.pushState({}, "", "/pommu/");
    at(document.body);
    install(window);
    const api = (window as unknown as { __snacchi: { protocol: number; site: string; refresh(): string; newItems(): number | null; swipeFree(x: number, y: number): boolean } }).__snacchi;
    expect(api).toMatchObject({ protocol: 1, site: "pommu" });
    install(window);
    expect((window as unknown as { __snacchi: unknown }).__snacchi).toBe(api);
    expect(api.refresh()).toBe("reload");
    expect(api.newItems()).toBeNull(); // 一覧がまだない
    for (const path of ["", "/images/1"]) {
      window.history.pushState({}, "", `/pommu/posts/${PID}${path}`); // 投稿や画像を開いている間は見送る
      expect(api.refresh()).toBe("busy");
      expect(api.swipeFree(1, 1)).toBe(path === ""); // 画像の上の横の動きはサイトのもの
    }
    window.history.pushState({}, "", "/pommu/");
    expect(api.refresh()).toBe("reload");
  });

  it("サイトのリスナーに右ボタンのイベントが届かず、左ボタンは届く", () => {
    takeBackRightClick(window);
    const seen: string[] = [];
    const el = document.body;
    el.addEventListener("contextmenu", () => seen.push("contextmenu"));
    el.addEventListener("mousedown", (e) => seen.push(`down${e.button}`));
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
    el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 2 }));
    el.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 0 }));
    expect(seen).toEqual(["down0"]);
  });
});

describe("新着の元になる一覧（Timeline）", () => {
  const listUrl = (extra = "") => new URL(`https://ch.dlsite.com/api/pommu/posts?ageCategory=1&limit=30&type=public${extra}`);
  const stored = (createdAt: string) => ({ postId: PID, accountId: "1", createdAt, images: [] });
  const at10 = Date.parse("2026-01-01T10:00:00");

  it("先頭からの一覧だけを覚え、続きや 1 件の応答では変わらない", () => {
    const t = new Timeline();
    expect(t.stamps()).toEqual([]);
    t.onInitialPosts([stored("2026-01-01 10:00:00")]);
    expect(t.stamps()).toEqual([at10]);
    t.onResponse(listUrl(), [stored("2026-01-01 10:00:05"), stored("2026-01-01 10:00:00")]);
    t.onResponse(listUrl("&nextCursor=c"), [stored("2025-01-01 10:00:00")]);
    t.onResponse(new URL(`https://ch.dlsite.com/api/pommu/posts/${PID}`), [stored("2027-01-01 10:00:00")]);
    t.onInitialPosts([stored("2025-01-01 10:00:00")]);
    expect(t.stamps()).toEqual([at10 + 5000, at10]);
  });
});

describe("hookNetwork", () => {
  it("fetch の投稿 API の応答を取り込み、応答はそのまま返す", async () => {
    const win = {
      location: window.location,
      XMLHttpRequest: window.XMLHttpRequest,
      fetch: async () => new Response(listBody(entry(PID, 1000001, "2026-01-01 10:00:00", [IMG1]))),
    } as unknown as Window & typeof globalThis;
    const store = new PostStore();
    hookNetwork(win, store, new Timeline());
    const r = await win.fetch("/api/pommu/posts?ageCategory=1&limit=30&type=public");
    expect(await r.text()).toContain(PID);
    await vi.waitFor(() => expect(store.get(PID)?.images).toHaveLength(1));
  });
});

describe("いいね", () => {
  const like = (state: string) => `<button data-testid="like-button"><svg data-testid="like-icon-${state}"></svg></button>`;

  it("アイコンが active なら付いていて、投稿の画像が分かる", () => {
    const store = new PostStore();
    const rule = likeRule(document, store, () => store.ingest(listBody(entry(PID, 1000001, "2026-01-01 10:00:00", [IMG1, IMG2]))));
    document.body.innerHTML = item(1000001, "2026-01-01 10:00:00", grid(PID, [IMG1]) + like("inactive"));
    let target: Element | null = null;
    window.addEventListener("click", (e) => (target = rule.target(e)), { capture: true, once: true });
    q("[data-testid=like-button] svg")!.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    expect(target).toBe(q("[data-testid=like-button]"));
    expect(rule.isLiked(target!)).toBe(false);
    expect(rule.post(target!)).toMatchObject({ ok: true, post: { postId: PID, media: [{ mediaId: IMG1 }, { mediaId: IMG2 }] } });
    target!.innerHTML = `<svg data-testid="like-icon-active"></svg>`;
    expect(rule.isLiked(target!)).toBe(true);
  });
});

it("表示名は、リンクの中の番号を除いたもの。引用された投稿の名前は使わない", () => {
  const link = (name: string, id: number) => `<a data-testid="post-username-link" href="/pommu/profile/${id}"><p><span>${name}<span>ID:${id}</span></span></p></a>`;
  document.body.innerHTML = `<div data-testid="post-timeline-item"><div data-testid="post-quote-item">${link("引用の人", 2)}</div>${link("さんぷる＠東A01", 1)}<p id="t">t</p></div>`;
  at(q("#t"));
  expect(nameAt(document, 1, 1)).toBe("さんぷる＠東A01");
});
