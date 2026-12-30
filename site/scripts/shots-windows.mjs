// Windows 版の画面を撮る。アプリの画面そのもの（desktop/src）を、開発用の見本データで開く。
//   node scripts/shots-windows.mjs [名前の一部]
// サイトのページは出ないので、アカウントやタイムラインは写らない
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { saveShot } from "./shot-store.mjs";

const PORT = 1421;
const desktop = fileURLToPath(new URL("../../desktop", import.meta.url));
const only = process.argv[2] ?? "";

/** 画面の一部だけを撮るときの余白 */
const PAD = 16;

/**
 * 1 枚ずつの撮り方。`query` は見本データの選び方、`go` は撮る前の操作、
 * `crop` は撮る範囲（なければ全体）、`marks` は囲む場所（番号は並び順）
 */
const shots = (tr) => {
  const button = (page, ja, en) => page.getByRole("button", { name: tr(ja, en), exact: true });
  const menu = (page) => page.getByRole("button", { name: tr("カラムのメニュー", "Column menu") }).first();
  const settings = (page) => button(page, "設定", "Settings").click();
  const section = (id) => (page) => page.locator(`section[aria-labelledby="${id}"]`);
  const dialog = (page) => page.locator(".dialog");
  const edit = (page) => page.getByRole("button", { name: /を編集$|^Edit / }).first();
  const editSet = async (page) => {
    await settings(page);
    await edit(page).click();
  };
  return {
    empty: { query: "scenario=empty", size: [900, 560], marks: (p) => [p.locator(".empty-sites")] },
    "add-column": {
      query: "scenario=empty", size: [900, 640], go: (p) => p.locator(".site-row").first().click(), crop: dialog,
      marks: (p) => [p.locator(".site-grid"), p.locator(".radio-list"), p.locator(".dialog-actions .primary")],
    },
    main: {
      query: "scenario=guide", size: [850, 520],
      marks: (p) => [button(p, "カラムを追加", "Add column"), button(p, "まとめて検索", "Search sites"), button(p, "コピーした URL を開く", "Open copied URL"), button(p, "あとで見る", "Saved for later"), button(p, "設定", "Settings"), menu(p)],
    },
    "column-menu": {
      query: "scenario=guide&sets=2", size: [1240, 680], go: (p) => menu(p).click(), crop: (p) => p.locator(".column").first(),
      marks: (p) => [p.locator(".menu-row.wrap").first(), p.locator(".menu-check").first(), p.locator(".menu-zoom"), p.locator(".menu-sets")],
    },
    "column-icon": {
      query: "scenario=guide", size: [1240, 560], crop: (p) => p.locator(".column").first(),
      go: async (p) => {
        await menu(p).click();
        await p.getByRole("menuitem", { name: tr("ファビコン", "Site favicon") }).click();
        await p.locator(".column-icon").first().waitFor();
        await menu(p).click();
      },
      marks: (p) => [p.locator(".column .column-icon"), p.locator(".icon-row")],
    },
    "start-page-list": {
      query: "scenario=guide&list", size: [1240, 600], go: (p) => menu(p).click(), crop: (p) => p.locator(".column").first(),
      marks: (p) => [menu(p), p.getByRole("menuitem", { name: tr("表示中のリストを最初に開く", "Set this list as start page") })],
    },
    "save-liked": {
      query: "scenario=guide", size: [1240, 600], crop: (p) => p.locator(".column").first(),
      go: async (p) => {
        await menu(p).click();
        await p.locator(".menu-check input").nth(1).check();
      },
      marks: (p) => [menu(p), p.locator(".menu-check").nth(1)],
    },
    search: {
      query: "scenario=guide", size: [900, 560],
      go: async (p) => {
        await button(p, "まとめて検索", "Search sites").click();
        await p.locator(".dialog input[type=search]").fill(tr("水彩", "watercolor"));
      },
      marks: (p) => [button(p, "まとめて検索", "Search sites"), p.locator(".dialog input[type=search]"), p.locator(".dialog .radio-list"), p.locator(".dialog-actions .primary")],
    },
    "read-later": {
      query: "scenario=guide", size: [1240, 560], go: (p) => button(p, "あとで見る", "Saved for later").click(),
      marks: (p) => [button(p, "あとで見る", "Saved for later"), p.locator(".later-card").first(), p.locator(".later-list .icon-button").first()],
    },
    "later-tag": {
      query: "scenario=guide", size: [1240, 620], crop: (p) => p.locator(".later-item").nth(1),
      go: async (p) => {
        await button(p, "あとで見る", "Saved for later").click();
        await p.locator(".later-add").nth(1).click();
      },
      marks: (p) => [p.locator(".later-add").nth(1), p.locator(".later-picker-tags"), p.locator(".later-picker input")],
    },
    sync: {
      query: "scenario=guide&sync=on", size: [1240, 1300], crop: section("s-sync"),
      go: async (p) => {
        await settings(p);
        await button(p, "スマホをつなぐ", "Connect a phone").click();
      },
      marks: (p) => [section("s-sync")(p).locator(".check"), p.locator(".sync-qr svg")],
    },
    "profile-sync": {
      query: "scenario=guide&sync=on&phone", size: [900, 620], crop: dialog,
      go: async (p) => {
        await button(p, "カラムを追加", "Add column").click();
        await button(p, "登録済みから選ぶ", "Choose existing").click();
      },
      marks: (p) => [p.locator(".reuse-groups .radio-list").last()],
    },
    "set-tabs": { query: "scenario=guide&sets=2", size: [1240, 420], marks: (p) => [p.locator(".set-tabs")] },
    sets: {
      query: "scenario=guide&sets=2", size: [1240, 900], go: editSet, crop: section("s-sets"),
      marks: (p) => [button(p, "セットを追加", "Add set"), edit(p), p.locator(".set-columns").getByRole("button", { name: tr("カラムを追加", "Add column") })],
    },
    "column-id": { query: "scenario=guide", size: [1240, 900], go: editSet, crop: section("s-sets"), marks: (p) => [edit(p), p.locator(".column-id").nth(1)] },
    refresh: {
      query: "scenario=guide", size: [1240, 1100], crop: section("s-auto"),
      go: async (p) => {
        await settings(p);
        await p.getByLabel(tr("通知を止める時間帯", "Quiet hours")).check();
      },
      marks: (p) => [section("s-auto")(p).locator("select").first(), section("s-auto")(p).locator("li .check").first(), p.locator(".quiet-hours")],
    },
    tray: { query: "scenario=guide", size: [1240, 900], go: settings, crop: section("s-start"), marks: (p) => [section("s-start")(p).locator(".check").nth(1)] },
    language: { query: "scenario=guide", size: [1240, 1100], go: settings, crop: section("s-lang"), marks: () => [] },
    shortcuts: { query: "scenario=guide", size: [1240, 1300], go: settings, crop: section("s-keys"), marks: () => [] },
    file: { query: "scenario=guide", size: [1240, 1300], go: settings, crop: section("s-file"), marks: (p) => [button(p, "書き出す", "Export"), button(p, "読み込む", "Import")] },
    "choose-column": { query: "scenario=guide", size: [900, 560], go: (p) => button(p, "コピーした URL を開く", "Open copied URL").click(), crop: dialog, marks: () => [] },
    "update-dialog": { query: "scenario=guide&update=available", size: [900, 560], crop: dialog, marks: (p) => [p.locator(".dialog-actions .primary")] },
    "update-settings": {
      query: "scenario=guide&update=later", size: [1240, 900], crop: (p) => p.locator(".settings-head"),
      go: (p) => p.getByRole("button", { name: /更新あり|update available/ }).click(), marks: (p) => [p.locator(".settings-head .primary")],
    },
  };
};

async function take(browser, url, lang, name, { query, size: [width, height], go, crop, marks }) {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2, locale: lang === "ja" ? "ja-JP" : "en-US" });
  await page.goto(`${url}?lang=${lang}&${query}`);
  await page.locator(".app:not([aria-busy])").waitFor();
  await page.waitForTimeout(400);
  await go?.(page);
  await page.waitForTimeout(300);
  await page.evaluate(() => document.activeElement?.blur());
  await page.mouse.move(0, 0);
  const target = crop?.(page);
  await target?.scrollIntoViewIfNeeded();
  const area = (await target?.boundingBox()) ?? { x: 0, y: 0, width, height };
  const pad = target ? PAD : 0;
  const [left, top] = [Math.max(0, area.x - pad), Math.max(0, area.y - pad)];
  const [right, bottom] = [Math.min(width, area.x + area.width + pad), Math.min(height, area.y + area.height + pad)];
  const boxes = await Promise.all(marks(page).map(async (m) => {
    const b = await m.boundingBox();
    return [b.x - left - 4, b.y - top - 4, b.x + b.width - left + 4, b.y + b.height - top + 4].map((n) => n * 2);
  }));
  await saveShot(lang, `windows-${name}`, await page.screenshot({ clip: { x: left, y: top, width: right - left, height: bottom - top } }), boxes);
  await page.close();
}

const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "--port", String(PORT)], { cwd: desktop, stdio: "ignore" });
const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL ?? "msedge" });
try {
  const url = `http://localhost:${PORT}/`;
  for (let i = 0; !(await fetch(url).then((r) => r.ok, () => false)); i++) {
    if (i > 60) throw new Error("vite が起動しません");
    await new Promise((done) => setTimeout(done, 500));
  }
  for (const lang of ["ja", "en"]) {
    const all = Object.entries(shots((ja, en) => (lang === "ja" ? ja : en))).filter(([name]) => name.includes(only));
    await Promise.all(all.map(([name, how]) => take(browser, url, lang, name, how)));
  }
} finally {
  await browser.close();
  server.kill();
}
