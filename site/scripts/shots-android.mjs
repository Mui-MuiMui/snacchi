// Android の画面を、エミュレーターで撮る。使い方と準備は README.md
//   node scripts/shots-android.mjs <ja|en> <download|install|scan|update|dialog|add|app|icon|search|later|sync|profiles> ...
// アカウントやタイムラインが写らないように、まっさらの仮想スマホで、ログインせずに撮る
import { execFileSync } from "node:child_process";
import { createServer } from "node:http";
import sharp from "sharp";
import { saveShot } from "./shot-store.mjs";

const { ADB = "adb", SERIAL = "emulator-5554", RELEASE_APK, OLD_APK, DEBUG_APK } = process.env;
const [lang, ...flows] = process.argv.slice(2);
const PACKAGE = "app.snacchi";
const tr = (ja, en) => (lang === "ja" ? ja : en);

const adb = (...args) => execFileSync(ADB, ["-s", SERIAL, ...args], { maxBuffer: 1e8, stdio: ["pipe", "pipe", "ignore"] });
const sh = (command) => adb("shell", command).toString().trim();
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function nodes() {
  const xml = adb("exec-out", "uiautomator dump /dev/tty").toString();
  return [...xml.matchAll(/<node [^>]*>/g)].map(([node]) => {
    const get = (key) => new RegExp(` ${key}="([^"]*)"`).exec(node)?.[1] ?? "";
    return { text: get("text") || get("content-desc"), type: get("class").split(".").pop(), box: get("bounds").match(/\d+/g)?.map(Number) ?? [0, 0, 0, 0] };
  });
}

/** 文字が出るまで待つ。`nth` は、同じ文字がいくつもあるときの順番 */
async function find(text, nth = 0) {
  for (let i = 0; i < 25; i++) {
    const all = nodes();
    const same = all.filter((n) => n.text === text);
    const hit = (same.length > 0 ? same : all.filter((n) => n.text.includes(text))).at(nth);
    if (hit) return hit;
    await sleep(500);
  }
  throw new Error(`「${text}」が画面に出ません:\n${nodes().map((n) => n.text).filter(Boolean).join("\n")}`);
}
const grow = ([l, t, r, b], by = 14) => [Math.max(4, l - by), Math.max(4, t - by), Math.min(1076, r + by), Math.min(2396, b + by)];
const boxOf = async (text, nth) => grow((await find(text, nth)).box);
/** 文字だけの大きさで返る部品（Compose のボタンなど）は、押せる範囲まで広げて囲む */
const around = async (text, x, y, nth) => {
  const [l, t, r, b] = (await find(text, nth)).box;
  return [Math.max(8, l - x), t - y, Math.min(1072, r + x), b + y];
};
const tapAt = async (x, y) => { sh(`input tap ${x} ${y}`); await sleep(700); };
const tap = async (text, nth) => { const [l, t, r, b] = (await find(text, nth)).box; await tapAt((l + r) >> 1, (t + b) >> 1); };
const shot = async (name, ...marks) => saveShot(lang, `android-${name}`, adb("exec-out", "screencap", "-p"), marks, 0.7);
const swipe = async (from, to) => { sh(`input swipe 540 ${from} 540 ${to} 500`); await sleep(700); };

/** メニューの項目 1 行。`last` があれば、その文字まで */
const menuRow = async (text, last = text) => [40, (await find(text)).box[1] - 40, 1040, (await find(last)).box[3] + 40];
/** 文字を含む、いちばん内側のボタン。画面が動いている間は、止まるまで待つ */
const buttonOf = async (text, nth = 0) => {
  const area = ([l, t, r, b]) => (r - l) * (b - t);
  for (let i = 0; i < 10; i++) {
    const all = nodes();
    const inner = all.filter((n) => n.text === text).at(nth)?.box;
    const outer = inner && all.map((n) => n.box).filter((o) => o[0] <= inner[0] && o[1] <= inner[1] && o[2] >= inner[2] && o[3] >= inner[3] && area(o) > area(inner));
    if (outer?.length) return grow(outer.sort((p, q) => area(p) - area(q))[0], 8);
    await sleep(500);
  }
  throw new Error("ボタンが見つかりません：" + text);
};

function setUp() {
  sh(`cmd locale set-device-locale ${tr("ja-JP", "en-US")}`);
  sh("cmd uimode night no");
  // 時計や通知のアイコンを、いつも同じにする
  sh("settings put global sysui_demo_allowed 1");
  for (const c of ["enter", "clock -e hhmm 1000", "battery -e level 100 -e plugged false", "network -e wifi show -e level 4 -e fully true", "network -e mobile hide", "notifications -e visible false"]) sh(`am broadcast -a com.android.systemui.demo -e command ${c}`);
}
/** Play プロテクトは、一度通したアプリを覚えていて、次から警告を出さない */
const forgetScans = () => sh("pm clear com.android.vending");
const uninstall = () => { try { sh(`pm uninstall ${PACKAGE}`); } catch { /* 入っていない */ } };

/** 1 が「アプリをスキャン」、2 が「詳細」 */
const protectMarks = async () => [await around(tr("アプリをスキャン", "Scan app"), 300, 40), await around(tr("詳細", "More details"), 40, 30)];

/** Play プロテクトの「詳細」を開くと、文の最後の行に「スキャンせずにインストール」が出る */
async function skipScan(name) {
  await shot(`${name}-protect`, ...(await protectMarks()));
  await tap(tr("詳細", "More details"));
  const [, , , bottom] = (await find(tr("スキャンせずにインストール", "Install without scanning"))).box;
  await shot(`${name}-protect-details`, [270, bottom - 72, 810, bottom + 18]);
  await tapAt(540, bottom - 27);
}

const run = {
  /** Chrome でのダウンロードと、Chrome からのインストールの許可。Chrome の初回画面は、先に手で済ませておく */
  async download() {
    uninstall();
    sh("rm -f /sdcard/Download/snacchi*.apk; pm clear com.google.android.packageinstaller; appops set com.android.chrome REQUEST_INSTALL_PACKAGES default; am force-stop com.android.chrome");
    sh("am start -a android.intent.action.VIEW -d https://github.com/Mui-MuiMui/snacchi/releases/latest com.android.chrome");
    await sleep(6000);
    // リリースの説明が長いので、いちばん下の「Assets」まで一気に送る
    sh("for i in 1 2 3 4 5 6 7 8; do input swipe 540 2000 540 300 120; done");
    await sleep(1500);
    await shot("download-page", await boxOf("snacchi.apk"));
    await tap("snacchi.apk");
    await shot("download-warning", await boxOf(tr("ダウンロードを続行", "Download anyway")));
    await tap(tr("ダウンロードを続行", "Download anyway"));
    // 完了の知らせはすぐに消えるので、撮ったらすぐに押す
    const open = (await find(tr("開く", "Open"))).box;
    await shot("download-done", grow(open));
    await tapAt((open[0] + open[2]) >> 1, (open[1] + open[3]) >> 1);
    const allow = tr("今回のみ", "Only this time");
    await shot("download-allow", await boxOf(allow));
    await tap(allow);
    await sleep(1500);
    console.log(nodes().filter((n) => n.text).map((n) => n.text.slice(0, 80)).slice(-8).join("\n"));
  },
  /** 「ファイル」アプリから、APK を初めてインストールする */
  async install() {
    uninstall();
    forgetScans();
    sh("rm -f /sdcard/Download/snacchi.apk; pm clear com.google.android.packageinstaller; am force-stop com.google.android.documentsui");
    adb("push", RELEASE_APK, "/sdcard/Download/snacchi.apk");
    sh("am start -a android.intent.action.VIEW_DOWNLOADS");
    await sleep(1500);
    await tap("snacchi.apk");
    await shot("install-unknown", await boxOf(tr("続行", "Continue")));
    await tap(tr("続行", "Continue"));
    await find(tr("このアプリをインストールしますか", "Install this app"));
    await shot("install-confirm", await boxOf(tr("インストール", "Install")));
    await tap(tr("インストール", "Install"));
    await skipScan("install");
    await shot("install-done", await boxOf(tr("開く", "Open")));
  },
  /** 「ファイル」アプリからのインストールで、Play プロテクトの「アプリをスキャン」を選ぶ。
   * アプリが Google に送信される。Google がもう知っているアプリでは警告が出ないので、SCAN_APK には古いリリースを使う */
  async scan() {
    uninstall();
    forgetScans();
    sh("rm -f /sdcard/Download/snacchi*.apk; am force-stop com.google.android.documentsui");
    adb("push", process.env.SCAN_APK, "/sdcard/Download/snacchi.apk");
    sh("am start -a android.intent.action.VIEW_DOWNLOADS");
    await sleep(1500);
    await tap("snacchi.apk");
    await sleep(1000);
    if (nodes().some((n) => n.text === tr("続行", "Continue"))) await tap(tr("続行", "Continue"));
    await tap(tr("インストール", "Install"));
    await shot("install-protect", ...(await protectMarks()));
    await tap(tr("アプリをスキャン", "Scan app"));
    await shot("install-scanning"); // 数秒で結果に変わるので、すぐに撮る
    const install = tr("インストール", "Install");
    for (let i = 0; i < 40 && !nodes().some((n) => n.text === install); i++) await sleep(1000);
    console.log(nodes().map((n) => n.text).filter(Boolean).join("\n"));
    await shot("install-scanned", await around(install, 300, 40));
    await tap(install);
  },
  /** アプリの中から、OLD_APK を最新のリリースに更新する */
  async update() {
    uninstall();
    forgetScans();
    adb("install", OLD_APK);
    sh(`monkey -p ${PACKAGE} -c android.intent.category.LAUNCHER 1`);
    await tap("更新する"); // 0.3.0 は日本語だけ
    await find(tr("常に許可", "Always allow"));
    await shot("update-allow", await boxOf(tr("常に許可", "Always allow")));
    await tap(tr("常に許可", "Always allow"));
    await find(tr("このアプリを更新しますか", "Update this app"));
    await shot("update-confirm", await boxOf(tr("更新", "Update")));
    await tap(tr("更新", "Update"));
    await skipScan("update");
    await sleep(4000);
    console.log(sh(`dumpsys package ${PACKAGE} | grep versionName`));
  },
  /** snacchi の更新のダイアログ。DEBUG_APK は、手元のサーバーを見に行くビルド（docs/release.md） */
  async dialog() {
    const version = process.env.NEXT_VERSION;
    const server = createServer((_, res) => res.end(JSON.stringify({ tag_name: `v${version}`, assets: [{ name: "snacchi.apk" }, { name: "SHA256SUMS.txt" }] }))).listen(8799);
    // 同じ処理の中で adb を待つと、サーバーが答えられない。間を置いてから撮る
    adb("reverse", "tcp:8799", "tcp:8799");
    installDebug();
    launch();
    await sleep(5000);
    await shot("update-dialog", await buttonOf(tr("更新する", "Update"), -1));
    await tap(tr("あとで", "Later"));
    server.close();
  },
  /** カラムのない画面と、カラムの追加 */
  async add() {
    installDebug();
    launch();
    await sleep(2500);
    await shot("empty", await buttonOf(tr("カラムを追加", "Add column")));
    await tap(tr("カラムを追加", "Add column"));
    await sleep(600);
    const [, top] = (await find("X")).box;
    const [, , , bottom] = (await find("Web")).box;
    await shot("add-column", [40, top - 80, 1040, bottom + 20], await around(tr("新しいプロファイル", "New profile"), 110, 36), await buttonOf(tr("カラムを追加", "Add column"), -1));
  },
  /** カラムのメニューと、ほかのアプリのリンク */
  async app() {
    await launchWith({ "workspace.json": workspace() });
    await shot("main", await around(tr("メニュー", "Menu"), 20, 20));
    await tap(tr("メニュー", "Menu"));
    await sleep(800);
    await shot("column-menu", await menuRow(tr("自動更新", "Auto-refresh")), await menuRow(tr("新着を通知する", "Notify me")), await menuRow(tr("ホームを最初に開く", "Set Home as start page"), tr("上のタブで", "To start on a list")));
    const save = tr("いいねした画像・動画を保存", "Save liked images and videos");
    await tapAt(970, (await find(save)).box[1] + 20);
    await shot("save-liked", await menuRow(save));
    await tap(tr("設定", "Settings"));
    const links = tr("スマホの設定を開く", "Open phone settings");
    for (let i = 0; i < 6 && !nodes().some((n) => n.text === links); i++) await swipe(1900, 700);
    await shot("links-settings", await around(links, 64, 36));
    await tap(links);
    await sleep(1500);
    const add = tr("リンクを追加", "Add link");
    await shot("links-system", await around(tr("アプリ内", "In the app"), 150, 40), await around(add, 150, 40));
    await tap(add);
    // 一覧の並びは決まっていない
    for (const host of ["x.com", "twitter.com"]) await tap(host);
    await shot("links-choose", await boxOf("twitter.com"), await boxOf("x.com"), await boxOf(tr("追加", "Add"), -1));
    await tap(tr("追加", "Add"), -1);
    sh("am start -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d https://x.com/snacchi_example/status/1");
    await sleep(1500);
    console.log("x.com のリンクを開いたアプリ:", /ResumedActivity.*? u0 (\S+)/.exec(sh("dumpsys activity activities"))?.[1]);
  },
  /** カラムのアイコン */
  async icon() {
    const ws = workspace();
    const image = await sharp(await sampleThumb("#7aa7d9", "#dfe9f5")).resize(128).webp().toBuffer();
    ws.columns[0].icon = `data:image/webp;base64,${image.toString("base64")}`;
    await launchWith({ "workspace.json": ws });
    await tap(tr("メニュー", "Menu"));
    await sleep(800);
    const [, top] = (await find(tr("アイコン", "Icon"))).box;
    const [, , , bottom] = (await find(tr("元に戻す", "Reset"))).box;
    await shot("column-icon", [40, top - 20, 1040, bottom + 40]);
  },
  /** まとめて検索。言葉を入れるところまでで、検索はしない */
  async search() {
    await launchWith({ "workspace.json": workspace() });
    await tap(tr("メニュー", "Menu"));
    const open = tr("まとめて検索", "Search sites");
    await sleep(800);
    await shot("search-menu", await buttonOf(open));
    // キーボードを止める。日本語のキーボードは、英字をひらがなに変えてしまう
    const keyboards = sh("ime list -s").split(/\s+/);
    keyboards.forEach((id) => sh(`ime disable ${id}`));
    await tap(open);
    await sleep(1000);
    sh("input text snacchi");
    await sleep(500);
    const field = nodes().find((n) => n.type === "EditText").box;
    const [, first] = (await find("X")).box;
    const [, , , last] = (await find("Bluesky")).box;
    await shot("search", grow(field, 10), [40, first - 40, 1040, last + 40], await around(tr("検索", "Search"), 420, 36, -1));
    keyboards.forEach((id) => sh(`ime enable ${id}`));
    sh("ime reset");
  },
  /** 「あとで見る」の一覧。見本の投稿だけを入れる */
  async later() {
    const at = Date.UTC(2026, 11, 27) / 1000;
    const edit = (v) => ({ v, at });
    const tag = (id, name, color) => ({ site: "tag", url: `tag:${id}`, saved_at: at, edits: { name: edit(name), color: edit(color), used: edit(true) } });
    const post = (site, url, account, name, day, text = null, thumb = null, ...tags) => ({ site, url, account, name, text, thumb, saved_at: Date.UTC(2026, 11, day) / 1000, edits: Object.fromEntries(tags.map((id) => [`tag:${id}`, edit(true)])) });
    const posts = [
      post("x", "https://x.com/sample/status/100", "sample", tr("サンプル太郎", "Sample Taro"), 27, tr("来月のイベントのお知らせです。会場の地図と、当日の時間割をまとめました", "Next month’s event: here are the venue map and the schedule for the day"), "blue.jpg", "1"),
      post("bluesky", "https://bsky.app/profile/sample.example.com/post/3n5j4wsbv622a", "sample.example.com", tr("見本の色えんぴつ", "Pencil Sample"), 26, tr("色えんぴつの塗り方を 5 つの手順で書きました", "How I color with pencils, in five steps"), null, "2"),
      post("pommu", "https://ch.dlsite.com/pommu/posts/abc", "sample_art", null, 25, null, "orange.jpg"),
      post("crepu", "https://crepu.net/post/100", "sample_circle", tr("見本サークル", "Sample Circle"), 23, tr("新刊のサンプルを公開しました", "Preview pages of my new book are up"), null, "1"),
      tag("1", tr("イベント", "Events"), "red"), tag("2", tr("お絵かき", "Drawing"), "blue"), tag("3", tr("あとで読む", "To read"), null),
    ];
    await launchWith({
      "workspace.json": workspace(), "read-later.json": { posts },
      "read-later-thumbs/blue.jpg": await sampleThumb("#7aa7d9", "#dfe9f5"), "read-later-thumbs/orange.jpg": await sampleThumb("#d99a7a", "#f7e6dc"),
    });
    await tap(tr("メニュー", "Menu"));
    const open = tr("あとで見る", "Saved for later");
    await sleep(800);
    await shot("read-later-menu", await buttonOf(open));
    await tap(open);
    const [, top] = (await find(tr("サンプル太郎", "Sample Taro"))).box;
    const [, , , bottom] = (await find("2026")).box;
    const [l, t, r, b] = (await find(tr("一覧から削除", "from the list"))).box;
    await shot("read-later", [16, top - 24, l - 40, bottom + 20], grow([l, t, r, b], 24));
    const add = tr("＋ タグ", "+ Tag");
    await shot("later-tag-add", grow((await find(add)).box, 16));
    await tap(add);
    await sleep(800);
    const sheet = nodes();
    const last = (text) => sheet.filter((n) => n.text === text).at(-1).box;
    const [x1, y1] = last(tr("イベント", "Events"));
    const [, , x2, y2] = last(tr("あとで読む", "To read"));
    await shot("later-tag", grow([x1, y1, x2, y2], 30), await around(tr("新しいタグ", "New tag"), 60, 40));
  },
  /** PC との同期。つなぐ前の設定の画面 */
  async sync() {
    await launchWith({ "workspace.json": workspace() });
    await tap(tr("メニュー", "Menu"));
    await sleep(800);
    await tap(tr("設定", "Settings"));
    const scan = tr("QR コードを読み取る", "Scan QR code");
    for (let i = 0; i < 12 && !nodes().some((n) => n.text === scan && n.box[3] < 1900); i++) await swipe(1800, 1200);
    await shot("sync", await around(scan, 60, 24));
  },
  /** 同期するプロファイルを選ぶ画面。PC は見つからないので、前の同期で届いたことにする */
  async profiles() {
    const profiles = [{ site: "pommu", name: "Pommu" }, { site: "misskey_io", name: tr("Misskey 趣味", "Misskey hobby") }];
    const sync = { later: { on: true, at: 0 }, profiles: { on: true, at: 1 }, items: [{ site: "x", name: tr("X メイン", "X main"), state: "on", at: 1 }] };
    const now = Math.floor(Date.now() / 1000);
    await launchWith({ "workspace.json": { ...workspace(), sync }, "sync.json": { port: 47615, key: "A".repeat(43), hosts: [], pc: "PC", syncedAt: now - 3600, missedAt: now, pcVersion: null, profiles } });
    await tap(tr("メニュー", "Menu"));
    await sleep(800);
    await tap(tr("設定", "Settings"));
    const last = profiles[1].name;
    for (let i = 0; i < 16 && !nodes().some((n) => n.text === last && n.box[3] < 2000); i++) await swipe(1800, 1300);
    await sleep(600);
    const [, , , bottom] = (await find(last)).box;
    const text = nodes().filter((n) => n.text === tr("プロファイル", "Profiles")).at(-1).box;
    const [, top] = nodes().filter((n) => n.text === sync.items[0].name).at(-1).box;
    await shot("profile-sync", [60, text[1] - 30, 1020, text[3] + 30], [60, top - 40, 1020, bottom + 60]);
  },
};
/** 「あとで見る」の見本の画像。実在の投稿を使わないための、図形だけの絵 */
const sampleThumb = (ink, paper) => sharp(Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="0 0 72 72"><rect width="72" height="72" fill="${paper}"/><circle cx="50" cy="22" r="9" fill="${ink}" opacity=".6"/><path d="M0 60 24 32l16 18 10-10 22 22v10H0z" fill="${ink}"/></svg>`)).jpeg().toBuffer();
/** 見本のカラム。ログインしていないので、サイトの最初の画面だけが出る */
function workspace() {
  const column = (id, site, profile, url) => ({ id, site, profile, url, width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: "s1" });
  return {
    columns: [column("c1", "x", "p1", "https://x.com/home"), column("c2", "bluesky", "p2", "https://bsky.app/")],
    sets: [{ id: "s1", name: tr("セット 1", "Set 1") }], current_set: "s1",
    profiles: [{ id: "p1", name: tr("X メイン", "X main"), site: "x" }, { id: "p2", name: "Bluesky", site: "bluesky" }], profile_seq: 2,
    settings: { save_root: "", filename_template: "{account}_{mediaId}", suspend_after_secs: 300, discard_after_secs: 1800, theme: "light", close_to_tray: false, quiet_hours: { on: false, start_mins: 1380, end_mins: 420 }, language: "system" },
  };
}
function installDebug() {
  uninstall();
  adb("install", "-g", DEBUG_APK);
}
/** アプリのデータに、見本のファイルを置いて起動する */
async function launchWith(files) {
  installDebug();
  launch();
  await sleep(1500);
  sh(`am force-stop ${PACKAGE}`);
  sh(`run-as ${PACKAGE} mkdir -p files/read-later-thumbs`);
  // Windows の adb は、標準入力の 0x1A で止まるので、文字にして渡す
  for (const [name, content] of Object.entries(files)) execFileSync(ADB, ["-s", SERIAL, "shell", `run-as ${PACKAGE} sh -c 'base64 -d > files/${name}'`], { input: (Buffer.isBuffer(content) ? content : Buffer.from(JSON.stringify(content))).toString("base64") });
  launch();
  await sleep(6000);
}
const launch = () => sh(`am start -n ${PACKAGE}/.MainActivity`);

setUp();
for (const flow of flows) await run[flow]();
