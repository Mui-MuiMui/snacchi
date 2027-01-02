// 開発時（vite dev）に、Tauri の外のブラウザで枠の UI を見るための見本データ。本番のビルドには入らない（ipc.ts を参照）。
import "./mock.css";
import fixture from "../../../adapters/fixtures/ipc/workspace.json";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { SyncChoices } from "../bindings/SyncChoices";
import type { SyncState } from "../bindings/SyncState";
import type { UpdateState } from "../bindings/UpdateState";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import settingsFile from "../../../adapters/fixtures/settings-file/windows.json";
import type { SettingsFile } from "../bindings/SettingsFile";
import type { Backend, ShellEvents } from "../ipc";
import { tr } from "../lang";
import { mockReadLater } from "./mockReadLater";

type Handler = (p: never) => void;

const ENGLISH_NAMES: Record<string, string> = { "X 本アカ": "X main", "X 趣味アカ": "X hobby", "Chiact 新規": "Chiact new", "絵を見る用": "Art", 交流用: "Friends", "セット 1": "Set 1" };

function sampleWorkspace(params: URLSearchParams): Workspace {
  const base = fixture as Workspace;
  if (params.get("scenario") === "empty") return { ...base, columns: [], profiles: [], settings: { ...base.settings, language: params.get("lang") === "en" ? "en" : base.settings.language } };
  if (params.get("scenario") === "guide") return guideWorkspace(base, params);
  // `?sets=2` で、セットを使っているところを見せる
  const many = params.get("sets") !== null;
  const other = many ? "s2" : "s1";
  const columns: Column[] = [
    ...base.columns,
    { id: "c6", site: "x", profile: "p5", url: "https://x.com/home", width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: other },
    { id: "c4", site: "chiact", profile: "p4", url: "https://chiact.example/login", width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: other },
    { id: "c5", site: "pommu", profile: "p2", url: "https://pommu.example/old", width_px: 300, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: other },
  ];
  const profiles = [
    ...base.profiles,
    { id: "p5", name: "X 趣味アカ", site: "x" as const },
    { id: "p4", name: "Chiact 新規", site: "chiact" as const },
  ];
  const theme = params.get("theme");
  // `?lang=en` で、英語の画面と見本を出す
  const english = params.get("lang") === "en";
  const settings = { ...base.settings, language: english ? ("en" as const) : base.settings.language, theme: theme === "dark" || theme === "light" ? theme : base.settings.theme };
  const sets = many ? [{ id: "s1", name: "絵を見る用" }, { id: "s2", name: "交流用" }] : base.sets;
  const named = <T extends { name: string }>(list: T[]): T[] => (english ? list.map((x) => ({ ...x, name: ENGLISH_NAMES[x.name] ?? x.name })) : list);
  return { columns, sets: named(sets), current_set: "s1", profiles: named(profiles), profile_seq: 5, settings, sync: sampleChoices(params) };
}

/** `?sync=on&phone` で、プロファイルも同期しているところを見せる */
function sampleChoices(params: URLSearchParams): SyncChoices {
  const on = params.has("phone");
  const items = ["X 本アカ", "X main", "X メイン"].map((name) => ({ site: "x" as const, name, state: "on" as const, at: 1 }));
  return { later: { on: true, at: 0 }, profiles: { on, at: 0 }, items: on ? items : [] };
}

/** 使い方のサイトに載せる画面（`site/scripts/shots-windows.mjs`）。知らせを出さず、URL は本物のサイトの最初のページにする */
function guideWorkspace(base: Workspace, params: URLSearchParams): Workspace {
  const ja = params.get("lang") !== "en";
  const many = params.get("sets") !== null;
  const column = (id: string, site: Column["site"], profile: string, url: string, set: string, auto_refresh_secs: number | null): Column => ({ id, site, profile, url, width_px: 380, zoom_percent: 100, auto_refresh_secs, notify: false, set });
  const columns = [
    column("c1", "x", "p1", "https://x.com/home", "s1", 300),
    column("c2", "x", "p2", "https://x.com/home", "s1", null),
    column("c3", "bluesky", "p3", "https://bsky.app/", "s1", 900),
    column("c4", "pommu", "p4", "https://ch.dlsite.com/pommu", "s2", null),
  ];
  const profiles: Workspace["profiles"] = [
    { id: "p1", name: ja ? "X メイン" : "X main", site: "x" },
    { id: "p2", name: ja ? "X 趣味" : "X hobby", site: "x" },
    { id: "p3", name: "Bluesky", site: "bluesky" },
    { id: "p4", name: "Pommu", site: "pommu" },
  ];
  const sets = many ? [{ id: "s1", name: ja ? "ふだん用" : "Everyday" }, { id: "s2", name: ja ? "絵を見る用" : "Art" }] : [{ id: "s1", name: ja ? "セット 1" : "Set 1" }];
  const settings = { ...base.settings, save_root: "C:\\Users\\you\\Pictures\\snacchi", language: ja ? ("ja" as const) : ("en" as const), theme: "light" as const };
  return { columns: columns.filter((c) => many || c.set === "s1"), sets, current_set: "s1", profiles: profiles.filter((p) => many || p.id !== "p4"), profile_seq: 4, settings, sync: sampleChoices(params) };
}

/** `&list` で、X のホーム上部のタブでリストを見ているところにする */
function guideStatus(c: Column, params: URLSearchParams): Partial<ColumnStatus> {
  return { can_go_back: false, home_list: params.get("list") !== null && c.site === "x" ? { url: "https://x.com/i/lists/1234567890" } : null };
}

function sampleStatuses(ws: Workspace, params: URLSearchParams): ColumnStatus[] {
  const by: Record<string, Partial<ColumnStatus>> = {
    c1: { new_items: 0, title: "ホーム / X" },
    c2: { new_items: 12, title: "Pommu" },
    c3: { title: "Bluesky" },
    c6: { new_items: 3, loading: true, title: "ホーム / X" },
    c4: { title: "ログイン" },
    c5: { lifecycle: "discarded", title: "Pommu" },
  };
  return ws.columns.map((c) => ({
    column: c.id, url: c.url, title: "", can_go_back: true, can_go_forward: false,
    loading: false, lifecycle: "live", new_items: 0, account: null, logged_in: null, home_list: null, load_error: null, ...(params.get("scenario") === "guide" ? guideStatus(c, params) : by[c.id]),
  }));
}

/** 「あとで見る」の見本の画像。実在の投稿を使わないための、図形だけの絵 */
const sampleThumb = (ink: string, paper: string): string =>
  `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 72 72"><rect width="72" height="72" fill="${paper}"/><circle cx="50" cy="22" r="9" fill="${ink}" opacity=".6"/><path d="M0 60 24 32l16 18 10-10 22 22v10H0z" fill="${ink}"/></svg>`)}`;

/** 読み取っても何も起きない見本の QR コード（中身は「snacchi」） */
const SAMPLE_QR = { size: 21, path: [0x1fcd7f, 0x104541, 0x174e5d, 0x175b5d, 0x174e5d, 0x105841, 0x1fd57f, 0x1b00, 0x1a5ced, 0x12fcb7, 0x1e0d68, 0x13ceaa, 0x1947d, 0xb4900, 0x39b7f, 0x1e8541, 0x1f745d, 0x84f5d, 0x2515d, 0x11a441, 0x5277f].flatMap((row, y) => Array.from({ length: 21 }, (_, x) => (row & (1 << x) ? `M${x} ${y}h1v1h-1z` : ""))).join("") };

export function createMockBackend(): Backend {
  const params = new URLSearchParams(location.search);
  document.documentElement.dataset.mock = ""; // 空き枠に「サイトが入る」目印を出す（styles.css）
  let ws = sampleWorkspace(params);
  const handlers = new Map<keyof ShellEvents, Set<Handler>>();
  const emit = <E extends keyof ShellEvents>(e: E, p: ShellEvents[E]) => handlers.get(e)?.forEach((h) => (h as (x: typeof p) => void)(p));
  let seq = 100;
  // `?update=available`、`later`（「あとで」を押したあと）、`downloading`、`draft`、`failed`
  const next = params.get("scenario") === "guide" ? "1.0.0" : "0.2.0";
  const updates = (): Record<string, UpdateState> => ({
    available: { type: "available", version: next, ask: true },
    later: { type: "available", version: next, ask: false },
    downloading: { type: "downloading", version: next, percent: 42 },
    draft: { type: "draft", version: next },
    failed: { type: "failed", version: next, message: tr("ダウンロードしたファイルが、リリースのものと一致しません", "The downloaded file doesn’t match the release") },
  });

  function reduce(cmd: WorkspaceCommand): Workspace {
    const cols = (f: (c: Column) => Column, id: string) => ws.columns.map((c) => (c.id === id ? f(c) : c));
    switch (cmd.type) {
      case "add_column":
        return { ...ws, columns: [...ws.columns, { id: `c${++seq}`, site: cmd.site, profile: cmd.profile, url: "", width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: cmd.set ?? ws.current_set }] };
      case "add_web_column":
        return { ...ws, columns: [...ws.columns, { id: `c${++seq}`, site: "web", profile: cmd.profile, url: cmd.url, home: cmd.url, width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: cmd.set ?? ws.current_set }] };
      case "remove_column": return { ...ws, columns: ws.columns.filter((c) => c.id !== cmd.id) };
      case "move_column": {
        const list = [...ws.columns]; const i = list.findIndex((c) => c.id === cmd.id);
        const to = list.indexOf(list.filter((c) => c.set === list[i]?.set)[cmd.to]!);
        const [m] = list.splice(i, 1); if (m) list.splice(to, 0, m);
        return { ...ws, columns: list };
      }
      case "set_column_width": return { ...ws, columns: cols((c) => ({ ...c, width_px: cmd.width_px }), cmd.id) };
      case "set_column_zoom": return { ...ws, columns: cols((c) => ({ ...c, zoom_percent: cmd.percent }), cmd.id) };
      case "set_auto_refresh": return { ...ws, columns: cols((c) => ({ ...c, auto_refresh_secs: cmd.every_secs }), cmd.id) };
      case "set_notify": return { ...ws, columns: cols((c) => ({ ...c, notify: cmd.on }), cmd.id) };
      case "set_save_liked": return { ...ws, columns: cols((c) => ({ ...c, save_liked: cmd.on }), cmd.id) };
      case "set_start_page": return { ...ws, columns: cols(({ start_url: _, ...c }) => (cmd.url === null ? c : { ...c, start_url: cmd.url }), cmd.id) };
      case "set_column_icon": return { ...ws, columns: cols(({ icon: _, ...c }) => (cmd.icon === null ? c : { ...c, icon: cmd.icon }), cmd.id) };
      case "move_column_to_set": return { ...ws, columns: cols((c) => ({ ...c, set: cmd.set }), cmd.id) };
      case "copy_column_to_set": return { ...ws, columns: [...ws.columns, ...ws.columns.filter((c) => c.id === cmd.id).map((c) => ({ ...c, id: `c${++seq}`, set: cmd.set }))] };
      case "add_set": {
        const id = `s${++seq}`;
        const copies = cmd.copy_current ? ws.columns.filter((c) => c.set === ws.current_set).map((c) => ({ ...c, id: `c${++seq}`, set: id })) : [];
        return { ...ws, sets: [...ws.sets, { id, name: cmd.name }], current_set: id, columns: [...ws.columns, ...copies] };
      }
      case "rename_set": return { ...ws, sets: ws.sets.map((s) => (s.id === cmd.id ? { ...s, name: cmd.name } : s)) };
      case "move_set": {
        const list = ws.sets.filter((s) => s.id !== cmd.id);
        list.splice(cmd.to, 0, ...ws.sets.filter((s) => s.id === cmd.id));
        return { ...ws, sets: list };
      }
      case "delete_set": {
        const sets = ws.sets.filter((s) => s.id !== cmd.id);
        return { ...ws, sets, current_set: ws.current_set === cmd.id ? sets[0]!.id : ws.current_set, columns: ws.columns.filter((c) => c.set !== cmd.id) };
      }
      case "switch_set": return { ...ws, current_set: cmd.id };
      case "create_profile": return { ...ws, profiles: [...ws.profiles, { id: `p${++seq}`, name: cmd.name, site: cmd.site }] };
      case "rename_profile": return { ...ws, profiles: ws.profiles.map((p) => (p.id === cmd.id ? { ...p, name: cmd.name } : p)) };
      case "set_sync_feature": return { ...ws, sync: { ...ws.sync, [cmd.feature]: { on: cmd.on, at: 0 } } };
      case "set_profile_sync": return { ...ws, sync: { ...ws.sync, items: [...ws.sync.items.filter((i) => !cmd.profiles.some((p) => i.site === p.site && i.name === p.name)), ...cmd.profiles.map((p) => ({ ...p, state: cmd.on ? ("on" as const) : ("off" as const), at: 0 }))] } };
      case "delete_profile": return { ...ws, profiles: ws.profiles.filter((p) => p.id !== cmd.id), columns: ws.columns.filter((c) => c.profile !== cmd.id) };
      case "update_settings": return { ...ws, settings: cmd.settings };
      // 入れ替えの本物は `apply.rs`
      case "import": return { ...ws, columns: ws.columns.slice(0, cmd.file.columns.length) };
    }
  }

  const later = mockReadLater(params, sampleThumb, (list) => emit("read_later", list));

  // `?sync=on`、`?sync=on&gap`、`?sync=error`
  const syncParam = params.get("sync");
  let sync: SyncState = { on: syncParam !== null, error: null, devices: [], qr: null, profiles: [] };
  if (syncParam === "on" && (params.get("scenario") !== "guide" || params.has("phone"))) sync.devices = [{ id: "d1", name: "Pixel 10", last_sync: 1798340000, version_gap: params.has("gap") ? tr("バージョンが違います（PC：1.4.0、スマホ：1.3.0 以前）。スマホの snacchi を更新してください", "Versions don’t match (PC: 1.4.0, phone: 1.3.0 or earlier). Update snacchi on your phone.") : null }];
  // `&phone` で、この PC にないプロファイルがスマホにあるところを見せる
  if (syncParam === "on" && params.has("phone")) sync.profiles = [{ site: "pommu", name: "Pommu" }, { site: "misskey_io", name: params.get("lang") === "en" ? "Misskey hobby" : "Misskey 趣味" }];
  if (syncParam === "error") sync.error = tr("スマホからの通信を受け取れません：ポートは使われています", "Can’t receive connections from your phone: the port is in use");
  const setSync = (next: Partial<SyncState>) => { sync = { ...sync, ...next }; emit("sync", sync); };

  return {
    getWorkspace: async () => {
      // 状態と知らせの見本は、画面が描かれたあとに流し込む
      setTimeout(() => {
        sampleStatuses(ws, params).forEach((s) => emit("column_status", s));
        if (!["empty", "guide"].includes(params.get("scenario") ?? "")) {
          emit("notice", { column: "c1", message: tr("URL をコピーしました", "URL copied"), failed: false });
          emit("download_progress", { column: "c2", file_name: "video.mp4", received_bytes: 18_000_000, total_bytes: 30_000_000 });
        }
        // 動画の保存が終わったところ（?scenario=saved）。進み具合の最後と結果の知らせは続けて届く
        if (params.get("scenario") === "saved") {
          setTimeout(() => {
            emit("download_progress", { column: "c2", file_name: "video.mp4", received_bytes: 30_000_000, total_bytes: 30_000_000 });
            emit("notice", { column: "c2", message: tr("保存しました：video.mp4", "Saved: video.mp4"), failed: false });
          }, 1500);
        }
      }, 50);
      return ws;
    },
    apply: async (cmd) => {
      ws = reduce(cmd);
      emit("workspace_changed", ws);
      if (cmd.type === "add_column") {
        const c = ws.columns[ws.columns.length - 1];
        if (c) emit("column_status", { column: c.id, url: c.url, title: "", can_go_back: false, can_go_forward: false, loading: true, lifecycle: "live", new_items: 0, account: null, logged_in: null, home_list: null, load_error: null });
      }
    },
    reportLayout: async (r) => { Object.assign(window, { __lastLayout: r }); },
    navigate: async () => {},
    setOverlay: async () => {},
    shellClicked: async () => {},
    reloadColumn: async (column) => emit("confirm_reload", column),
    focusColumn: async (column) => emit("column_focused", column),
    focusShell: async () => {},
    openCopiedUrl: async () => {
      const url = "https://x.com/sample/status/1";
      const mine = ws.columns.filter((c) => c.site === "x");
      if (mine.length > 1) return { type: "choose", site: "x", url, columns: mine.map((c) => c.id), reason: null };
      if (!mine[0]) return { type: "no_column", site: "x", url };
      emit("confirm_open", { column: mine[0].id, action: { type: "open", url } });
      return { type: "opening" };
    },
    takeLaunchUrl: async () => null,
    openUrl: async (column, url) => emit("confirm_open", { column, action: { type: "open", url } }),
    // `?drafts` で、どのカラムにも書きかけの文があるところを見せる
    search: async (columns, query) => { if (params.has("drafts")) columns.forEach((column) => emit("confirm_open", { column, action: { type: "search", query } })); },
    getReadLater: async () => later.list(),
    openReadLater: async (url) => {
      const mine = ws.columns.find((c) => url.includes(new URL(c.url).hostname));
      if (mine) emit("focus_column", mine.id);
      return { type: mine ? "opening" : "none" };
    },
    removeReadLater: async (url) => later.remove(url),
    editLaterTags: async (edit) => later.edit(edit),
    getSync: async () => sync,
    setSync: async (on) => setSync({ on, qr: null }),
    showSyncQr: async (show) => setSync({ qr: show ? SAMPLE_QR : null }),
    removeSyncDevice: async (id) => setSync({ devices: sync.devices.filter((d) => d.id !== id) }),
    // 読み取りの本物は `web_address.rs`
    parseWebAddress: async (text) => {
      if (text.includes("x.com")) return { type: "supported", site: "x", url: "https://x.com/sample" };
      if (!text.includes(".")) return { type: "invalid" };
      const url = new URL(text.includes("://") ? text : `https://${text}`);
      return { type: "web", url: url.href, host: url.host };
    },
    // 1 つ目は開けない画像。次の候補に進む
    fetchFavicon: async (_, skip) => (skip > 1 ? null : { image: skip === 0 ? "data:image/png;base64,AAAA" : sampleThumb("#7aa7d9", "#dfe9f5"), index: skip }),
    pickFolder: async () => "C:\\Users\\you\\Pictures\\snacchi",
    exportSettings: async () => emit("notice", { column: null, message: tr("書き出しました：", "Exported: ") + "C:\\Users\\you\\Documents\\snacchi-settings-20261226.json", failed: false }),
    pickSettingsFile: async () => ({ file: settingsFile as SettingsFile, opens: settingsFile.columns.length, closes: ws.columns.length, closes_hidden: 0 }),
    getOsLang: async () => "ja",
    getVersion: async () => "0.1.0",
    getUpdate: async () => updates()[params.get("update") ?? ""] ?? { type: "none" },
    // `?check=found`、`?check=failed`
    checkUpdate: async () => {
      await new Promise((done) => setTimeout(done, 600));
      if (params.get("check") === "failed") throw tr("サーバーが 403 を返しました", "The server returned 403");
      if (params.get("check") !== "found") return false;
      emit("update", updates().later ?? { type: "none" });
      return true;
    },
    startUpdate: async (loseDrafts) => emit("update", (loseDrafts ? updates().downloading : updates().draft) ?? { type: "none" }),
    postponeUpdate: async () => emit("update", updates().later ?? { type: "none" }),
    getAutostart: async () => false,
    setAutostart: async (on) => on,
    listen: async (event, handler) => {
      let set = handlers.get(event);
      if (!set) handlers.set(event, (set = new Set()));
      const own: Handler = (p) => (handler as Handler)(p); // 同じ関数で 2 回聞かれても、片方だけを外せるように
      set.add(own);
      return () => void set.delete(own);
    },
  };
}
