import type { ColumnId } from "./bindings/ColumnId";
import type { ColumnStatus } from "./bindings/ColumnStatus";
import type { ConfirmOpen } from "./bindings/ConfirmOpen";
import type { CopiedUrl } from "./bindings/CopiedUrl";
import type { DownloadProgress } from "./bindings/DownloadProgress";
import type { Favicon } from "./bindings/Favicon";
import type { Lang } from "./bindings/Lang";
import type { LaterList } from "./bindings/LaterList";
import type { LayoutReport } from "./bindings/LayoutReport";
import type { NavigateAction } from "./bindings/NavigateAction";
import type { Notice } from "./bindings/Notice";
import type { PickedSettings } from "./bindings/PickedSettings";
import type { Shortcut } from "./bindings/Shortcut";
import type { SyncState } from "./bindings/SyncState";
import type { TagEdit } from "./bindings/TagEdit";
import type { UpdateState } from "./bindings/UpdateState";
import type { WebAddress } from "./bindings/WebAddress";
import type { Workspace } from "./bindings/Workspace";
import type { WorkspaceCommand } from "./bindings/WorkspaceCommand";

/** Rust → UI のイベント（architecture.md §4.3）。名前は `ipc.rs` の `event` と同じ */
export type ShellEvents = {
  workspace_changed: Workspace;
  column_status: ColumnStatus;
  notice: Notice;
  /** 変わったあとの「あとで見る」の一覧 */
  read_later: LaterList;
  /** `snacchi.exe <URL>` で URL を渡された。`takeLaunchUrl` で取りに行く */
  launch_url: null;
  focus_column: ColumnId;
  confirm_open: ConfirmOpen;
  confirm_reload: ColumnId;
  /** サイトが入力先になったカラム */
  column_focused: ColumnId;
  shortcut: Shortcut;
  /** サイトの上の横スクロール。カラムの列を動かす幅（px） */
  scroll_columns: number;
  download_progress: DownloadProgress;
  update: UpdateState;
  sync: SyncState;
};

/** 枠の UI と Rust の境界。本番は Tauri、開発時のブラウザ表示では見本データ（`dev/mockBackend.ts`）が実装する */
export interface Backend {
  getWorkspace(): Promise<Workspace>;
  apply(cmd: WorkspaceCommand): Promise<void>;
  reportLayout(report: LayoutReport): Promise<void>;
  navigate(column: ColumnId, action: NavigateAction): Promise<void>;
  setOverlay(open: boolean): Promise<void>;
  /** 枠の UI がクリックされたことを知らせる。最小化から戻したとき、サイトへ入力先を戻すかどうかの判断に使う */
  shellClicked(): Promise<void>;
  /** 再読み込みする。書きかけの文があれば `confirm_reload` が届く */
  reloadColumn(column: ColumnId): Promise<void>;
  /** カラムのサイトへ入力先を移す */
  focusColumn(column: ColumnId): Promise<void>;
  /** 枠の UI へ入力先を移す。キーでダイアログを開く前に呼ぶ */
  focusShell(): Promise<void>;
  /** コピーしてある URL を、そのサイトのカラムで開く */
  openCopiedUrl(): Promise<CopiedUrl>;
  /** 起動のときに渡された URL を 1 つ、そのサイトのカラムで開く。もうなければ null */
  takeLaunchUrl(): Promise<CopiedUrl | null>;
  /** 選んだカラムで URL を開く。書きかけの文があれば `confirm_open` が届く */
  openUrl(column: ColumnId, url: string): Promise<void>;
  /** 選んだカラムで、それぞれのサイトの検索のページを開く。書きかけの文があるカラムは、`confirm_open` が届く */
  search(columns: ColumnId[], query: string): Promise<void>;
  /** 「あとで見る」の一覧とタグ */
  getReadLater(): Promise<LaterList>;
  /** 一覧の投稿を、そのサイトのカラムで開く */
  openReadLater(url: string): Promise<CopiedUrl>;
  removeReadLater(url: string): Promise<void>;
  /** 「あとで見る」のタグを変える。変わったら `read_later` が届く */
  editLaterTags(edit: TagEdit): Promise<void>;
  /** 「あとで見る」の同期。変わったら `sync` が届く */
  getSync(): Promise<SyncState>;
  setSync(on: boolean): Promise<void>;
  /** スマホで読み取る QR コードを出す、閉じる */
  showSyncQr(show: boolean): Promise<void>;
  removeSyncDevice(id: string): Promise<void>;
  /** カラムの追加で入れた URL を読み取る */
  parseWebAddress(text: string): Promise<WebAddress>;
  /** いま開いているページのファビコン。候補の `skip` 番目から探す。なければ null */
  fetchFavicon(column: ColumnId, skip: number): Promise<Favicon | null>;
  /** 保存先フォルダを選ぶダイアログ。選ばなかったら null */
  pickFolder(): Promise<string | null>;
  /** カラムと設定を、選んだ場所に書き出す。結果は `notice` で届く */
  exportSettings(): Promise<void>;
  /** 書き出したファイルを選んで読む。まだ何も変えない。選ばなかったときと、読めないとき（`notice` が届く）は null */
  pickSettingsFile(): Promise<PickedSettings | null>;
  /** 設定が「OS に合わせる」のときの言語 */
  getOsLang(): Promise<Lang>;
  getVersion(): Promise<string>;
  getUpdate(): Promise<UpdateState>;
  /** 新しいバージョンがあれば `true` で、`update` も届く。確認できなければ、理由の文を投げる */
  checkUpdate(): Promise<boolean>;
  /** 新しい版に入れ替えて起動し直す。書きかけの文があれば `draft` で止まり、`loseDrafts` で続ける */
  startUpdate(loseDrafts: boolean): Promise<void>;
  /** 見つけた版を後回しにする。その版は、もうダイアログで知らせない */
  postponeUpdate(): Promise<void>;
  /** PC の起動時に開くか。持ち主は Windows（レジストリ）なので、`Settings` には入れない */
  getAutostart(): Promise<boolean>;
  /** 変えたあとの状態を返す。変えられなければ `notice` が届く */
  setAutostart(on: boolean): Promise<boolean>;
  listen<E extends keyof ShellEvents>(event: E, handler: (payload: ShellEvents[E]) => void): Promise<() => void>;
}

async function tauriBackend(): Promise<Backend> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const { getVersion } = await import("@tauri-apps/api/app");
  return {
    getWorkspace: () => invoke<Workspace>("get_workspace"),
    apply: (cmd) => invoke("apply", { cmd }),
    reportLayout: ({ rects, viewport, cutouts }) => invoke("report_layout", { rects, viewport, cutouts }),
    navigate: (column, action) => invoke("navigate", { column, action }),
    setOverlay: (open) => invoke("set_overlay", { open }),
    shellClicked: () => invoke("shell_clicked"),
    reloadColumn: (column) => invoke("reload_column", { column }),
    focusColumn: (column) => invoke("focus_column", { column }),
    focusShell: () => invoke("focus_shell"),
    openCopiedUrl: () => invoke<CopiedUrl>("open_copied_url"),
    takeLaunchUrl: () => invoke<CopiedUrl | null>("take_launch_url"),
    openUrl: (column, url) => invoke("open_url", { column, url }),
    search: (columns, query) => invoke("search", { columns, query }),
    getReadLater: () => invoke<LaterList>("get_read_later"),
    openReadLater: (url) => invoke<CopiedUrl>("open_read_later", { url }),
    removeReadLater: (url) => invoke("remove_read_later", { url }),
    editLaterTags: (edit) => invoke("edit_later_tags", { edit }),
    getSync: () => invoke<SyncState>("get_sync"),
    setSync: (on) => invoke("set_sync", { on }),
    showSyncQr: (show) => invoke("show_sync_qr", { show }),
    removeSyncDevice: (id) => invoke("remove_sync_device", { id }),
    parseWebAddress: (text) => invoke<WebAddress>("parse_web_address", { text }),
    fetchFavicon: (column, skip) => invoke<Favicon | null>("fetch_favicon", { column, skip }),
    pickFolder: () => invoke<string | null>("pick_folder"),
    exportSettings: () => invoke("export_settings"),
    pickSettingsFile: () => invoke<PickedSettings | null>("pick_settings_file"),
    getOsLang: () => invoke<Lang>("get_os_lang"),
    getVersion,
    getUpdate: () => invoke<UpdateState>("get_update"),
    checkUpdate: () => invoke<boolean>("check_update"),
    startUpdate: (loseDrafts) => invoke("start_update", { loseDrafts }),
    postponeUpdate: () => invoke("postpone_update"),
    getAutostart: () => invoke<boolean>("get_autostart"),
    setAutostart: (on) => invoke<boolean>("set_autostart", { on }),
    listen: async (event, handler) => listen(event, (e) => handler(e.payload as never)),
  };
}

let backend: Promise<Backend> | undefined;

export function getBackend(): Promise<Backend> {
  backend ??= (async () => {
    const inTauri = "__TAURI_INTERNALS__" in window;
    // `import.meta.env.DEV` が偽の本番ビルドでは、この分岐ごと取り除かれて見本データは入らない
    if (import.meta.env.DEV && !inTauri) return (await import("./dev/mockBackend")).createMockBackend();
    return tauriBackend();
  })();
  return backend;
}
