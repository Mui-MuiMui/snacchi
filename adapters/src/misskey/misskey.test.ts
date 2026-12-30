// @vitest-environment-options {"url":"https://misskey.io/"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { install } from "../misskey_io/index";
import type { AdapterApi, ResolveResult } from "../protocol";
import { likeRule } from "./likes";
import { reader } from "./resolve";
import { NoteStore } from "./store";

// Misskey の応答と画面の構造をまねた合成データ
const MEDIA = "https://media.misskeyusercontent.jp/io";
const SERVER = { site: "misskey_io" as const, host: "misskey.io", mediaHosts: ["media.misskeyusercontent.jp", "proxy.misskeyusercontent.jp"] };
const file = (id: string, over: object = {}) => ({ id, type: "image/png", isSensitive: false, url: `${MEDIA}/${id}.webp`, thumbnailUrl: `${MEDIA}/thumbnail-${id}.webp`, ...over });
const note = (id: string, files: object[] = [], over: object = {}) => ({ id, user: { username: "sample", name: "見本 太郎", host: null }, text: "本文", cw: null, visibility: "public", files, ...over });
const setup = (...notes: object[]) => {
  const store = new NoteStore(SERVER.mediaHosts);
  store.ingest(JSON.stringify(notes));
  return { store, ...reader(SERVER, store) };
};

const head = (id: string, name = "sample") => `<header><a href="/@${name}">名前</a><div><a href="/notes/${id}"><time id="time-${id}">1分前</time></a></div></header>`;
const avatar = (name = "sample") => `<a href="/@${name}"><img id="icon" src="https://proxy.misskeyusercontent.jp/avatar/a?avatar=1"></a>`;
const image = (id: string, src = `src="${MEDIA}/thumbnail-${id}.webp"`) =>
  `<div><div><img id="${id}" ${src}></div><div><span id="over-${id}">ALT</span></div><button><i class="ti ti-dots"></i></button><button><i class="ti ti-eye-off"></i></button></div>`;
const react = (icon = "ti-plus") => `<button><i class="ti ti-repeat"></i></button><button><i id="react" class="ti ${icon}"></i></button>`;
const article = (id: string, body = "", icon?: string) =>
  `<article>${avatar()}<div>${head(id)}<div><span class="_selectable" id="text">画面の本文 <img alt=":cat:"></span><div>${body}</div></div>
   <div><button id="reaction"><img alt=":cat:"><span>3</span></button></div><footer>${react(icon)}</footer></div></article>`;
const simple = (id: string) => `<div>${avatar("other")}<div>${head(id, "other")}<div id="quoted">引用の本文</div></div></div>`;

const at = (id: string): void => void (document.elementFromPoint = () => document.getElementById(id));
const fixture = (name: string): ResolveResult => JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

beforeEach(() => {
  document.body.innerHTML = "";
  window.history.pushState({}, "", "/");
});

describe("resolveAt", () => {
  it("画像の上（重なったボタンや文字も）なら hit、ほかの場所なら null", () => {
    document.body.innerHTML = article("note1", image("file1") + image("file2"));
    const r = setup(note("note1", [file("file1"), file("file2")]));
    for (const id of ["file2", "over-file2"]) {
      at(id);
      expect(r.resolveAt(document, 0, 0)).toEqual(fixture("misskey_io-image"));
    }
    for (const id of ["text", "icon", "time-note1"]) {
      at(id);
      expect(r.resolveAt(document, 0, 0)).toMatchObject({ ok: true, hit: null, post: { postId: "note1" } });
    }
  });

  it("画像が 1 枚だけの投稿でも、本文の上なら hit は null", () => {
    document.body.innerHTML = article("note1", image("file1"));
    at("text");
    expect(setup(note("note1", [file("file1")])).resolveAt(document, 0, 0)).toMatchObject({ hit: null, post: { media: [{ mediaId: "file1" }] } });
  });

  it("動画は mp4 だけ", () => {
    document.body.innerHTML = article("note1", image("movie", `src="${MEDIA}/thumbnail-movie.webp"`));
    at("over-movie");
    const r = setup(note("note1", [file("other", { type: "video/webm", url: `${MEDIA}/other.webm` }), file("movie", { type: "video/mp4", url: `${MEDIA}/movie.mp4` })]));
    expect(r.resolveAt(document, 0, 0)).toMatchObject({ hit: 0, post: { media: [{ kind: "video", index: 0, mediaId: "movie", ext: "mp4", url: `${MEDIA}/movie.mp4` }] } });
  });

  it("動く画像を止めていて URL が違っても、画像の印で見分ける", () => {
    document.body.innerHTML = article("note1", image("file1", `src="https://proxy.misskeyusercontent.jp/static/a" data-marker="list:file1"`));
    at("file1");
    expect(setup(note("note1", [file("file1", { isSensitive: true })])).resolveAt(document, 0, 0)).toMatchObject({ hit: 0, post: { media: [{ mediaId: "file1" }] } });
  });

  it("「センシティブ」で隠れている画像は、表示するまで渡さない", () => {
    const r = setup(note("note1", [file("file1", { isSensitive: true, url: `${MEDIA}/file1.webp?sensitive=true` }), file("file2")]));
    const media = () => {
      const got = r.resolveAt(document, 0, 0);
      return got.ok && got.post.media.map((m) => [m.index, m.mediaId]);
    };
    at("text");
    document.body.innerHTML = article("note1", image("file1", "") + image("file2"));
    expect(media()).toEqual([[0, "file2"]]);
    expect(r.thumbAt(document, 0, 0)).toBe(`${MEDIA}/thumbnail-file2.webp`);
    document.body.innerHTML = article("note1", image("file1") + image("file2"));
    expect(media()).toEqual([[0, "file1"], [1, "file2"]]);
  });

  it("引用と返信の元は、それぞれのノート。リノートの見出しは、もとのノート", () => {
    document.body.innerHTML = `<div>${simple("parent").replaceAll("quoted", "replied")}<div id="renoted">誰かがリノート</div>${article("note1", simple("quote"))}</div>`;
    const r = setup();
    for (const [id, postId, account] of [["quoted", "quote", "other"], ["replied", "parent", "other"], ["renoted", "note1", "sample"], ["text", "note1", "sample"]] as const) {
      at(id);
      expect(r.resolveAt(document, 0, 0)).toMatchObject({ ok: true, post: { postId, account, url: `https://misskey.io/notes/${postId}` } });
    }
  });

  it("ノートのページ：主役は footer のリンク。データはページに書き込まれている", () => {
    window.history.pushState({}, "", "/notes/note1");
    const written = JSON.stringify({ note: note("note1", [file("file1")]) });
    document.body.innerHTML = `<script type="application/json" id="misskey_clientCtx">${written}</script>
      <article><header>${avatar()}</header><div id="text" class="_selectable">本文</div><footer><div><a href="/notes/note1"><time>12/29</time></a></div>${react()}</footer></article>`;
    at("text");
    expect(setup().resolveAt(document, 0, 0)).toMatchObject({ post: { postId: "note1", media: [{ mediaId: "file1" }] } });
  });

  it("画像を大きく開いているとき。隣に並ぶ前後の画像とは混ぜない", () => {
    document.body.innerHTML = `<main><div id="outside"><img src="${MEDIA}/file1.webp"></div></main>
      <div style="position: fixed"><div id="both"><div><img id="big1" src="${MEDIA}/file1.webp"></div><div id="around2"><img src="${MEDIA}/file2.webp"></div></div></div>`;
    const r = setup(note("note1", [file("file1"), file("file2")]));
    at("around2");
    expect(r.resolveAt(document, 0, 0)).toEqual(fixture("misskey_io-image"));
    document.getElementById("both")!.insertAdjacentHTML("beforeend", '<div><div id="covered" data-gallery-click-action="hidden">隠れている画像</div></div>');
    for (const id of ["both", "outside", "covered"]) {
      at(id);
      expect(r.resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "no_post" });
    }
  });
});

describe("本文と名前", () => {
  it("応答にあればそれを、なければ画面から読む。注釈は本文の前に付ける", () => {
    document.body.innerHTML = article("note1");
    at("text");
    const r = setup(note("note1", [], { cw: "注釈" }));
    expect(r.textAt(document, 0, 0)).toBe("注釈\n本文");
    expect(r.nameAt(document, 0, 0)).toBe("見本 太郎");
    expect(setup().textAt(document, 0, 0)).toBe("画面の本文 :cat:");
  });
});

describe("NoteStore", () => {
  it("知らないホスト、形式の分からないファイル、ノートではないものは捨てる", () => {
    const { store } = setup(note("note1", [file("a", { url: "https://evil.example/a.png" }), file("b", { type: "application/zip" }), file("../c"), file("d", { type: "image/jpeg", url: "https://proxy.misskeyusercontent.jp/image/files.example.com%2Fd" })]), { id: "chat", user: { username: "a" }, text: "秘密" });
    expect(store.get("note1")?.files.map((f) => [f.mediaId, f.ext])).toEqual([["d", "jpg"]]);
    expect(store.get("chat")).toBeUndefined();
    store.ingest("{ not");
  });

  it("ほかのサーバーのユーザー名の . は _ にする", () => {
    expect(setup(note("note1", [], { user: { username: "a.b", host: "example.com" } })).store.get("note1")?.account).toBe("a_b");
  });
});

describe("likeRule", () => {
  const press = (id: string) => {
    let target: Element | null = null;
    document.body.onclick = (e) => void (target = likeRule(() => ({ ok: false, reason: "no_post" })).target(e));
    document.getElementById(id)!.click();
    return target as Element | null;
  };

  it("「＋」と、付いているリアクションを押したとき。付いたかは「－」と塗りつぶしのハートで分かる", () => {
    const rule = likeRule(() => ({ ok: false, reason: "no_post" }));
    document.body.innerHTML = article("note1", image("file1"));
    expect(press("react")).toBe(document.querySelector("article"));
    expect(press("reaction")).toBe(document.querySelector("article"));
    expect(press("text")).toBeNull();
    expect(rule.isLiked(document.querySelector("article")!)).toBe(false);
    for (const icon of ["ti-minus", "ti-heart-filled"]) {
      document.body.innerHTML = article("note1", "", icon);
      expect(rule.isLiked(document.querySelector("article")!)).toBe(true);
    }
  });
});

describe("install", () => {
  it("WebSocket で届いたノートを読む", () => {
    class FakeSocket extends EventTarget {
      constructor(readonly url: string) {
        super();
      }
    }
    window.WebSocket = FakeSocket as unknown as typeof WebSocket;
    delete (window as { __snacchi?: unknown }).__snacchi;
    install(window);
    const send = (url: string, id: string) => new window.WebSocket(url).dispatchEvent(new MessageEvent("message", { data: JSON.stringify({ type: "channel", body: { type: "note", body: note(id) } }) }));
    send("wss://misskey.io/streaming?i=a", "live");
    send("wss://misskey.io/other", "other");
    document.body.innerHTML = article("live").replace('id="text"', 'id="a"') + article("other").replace('id="text"', 'id="b"');
    const a = (window as { __snacchi?: AdapterApi }).__snacchi!;
    expect(["a", "b"].map((id) => (at(id), a.textAt(0, 0)))).toEqual(["本文", "画面の本文 :cat:"]);
  });

  it("ノートの応答だけを読み、通知のボタンの数字を数える", async () => {
    const answers: Record<string, unknown> = { "/api/notes/timeline": [note("note1")], "/notes/note2.json": note("note2"), "/api/signin-flow": note("note3"), "/api/i": note("note4") };
    window.fetch = vi.fn(async (u: RequestInfo | URL) => new Response(JSON.stringify(answers[String(u)])));
    delete (window as { __snacchi?: unknown }).__snacchi; // 読み込んだときに一度入っている
    install(window);
    const a = (window as { __snacchi?: AdapterApi }).__snacchi!;
    for (const url of Object.keys(answers)) await (await window.fetch(url)).text();
    await new Promise((r) => setTimeout(r));
    document.body.innerHTML = ["note1", "note2", "note3", "note4"].map((id) => article(id).replace('id="text"', `id="text-${id}"`)).join("") + `<button><div><i class="ti ti-bell"></i><span><span class="_indicateCounter">99+</span></span></div></button>`;
    const texts = ["note1", "note2", "note3", "note4"].map((id) => (at(`text-${id}`), a.textAt(0, 0)));
    expect(texts).toEqual(["本文", "本文", "画面の本文 :cat:", "画面の本文 :cat:"]);
    expect(a.newItems()).toBe(99);
    window.history.pushState({}, "", "/my/notifications");
    expect(a.newItems()).toBe(0);
    expect(a.takeLiked?.()).toEqual([]);
  });
});
