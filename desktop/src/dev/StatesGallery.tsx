// 開発時だけ使う、カラムの状態の一覧（`?gallery=states`）。失敗など、本物の Rust がまだ知らせてこない状態も並べる。
import { useEffect } from "react";
import { applyTheme } from "../theme";
import type { Column } from "../bindings/Column";
import type { Notice } from "../bindings/Notice";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import { ColumnFrame } from "../components/ColumnFrame";

const col = (id: string, site: Column["site"], over: Partial<Column> = {}): Column => ({
  id, site, profile: id, url: "", width_px: 380, zoom_percent: 100, auto_refresh_secs: null, notify: false, set: "s1", ...over,
});
const st = (id: string, over: Partial<ColumnStatus>): ColumnStatus => ({
  column: id, url: "https://x.com/home", title: "", can_go_back: true, can_go_forward: false, loading: false, lifecycle: "live", new_items: 0, account: null, logged_in: null, home_list: null, load_error: null, ...over,
});

const CASES: Array<{ title: string; column: Column; name: string; status: ColumnStatus; failed?: boolean; notice?: Notice }> = [
  { title: "休止中", column: col("a", "x"), name: "X 本アカ", status: st("a", { lifecycle: "suspended" }) },
  { title: "閉じた（破棄済み）", column: col("b", "pommu"), name: "Pommu", status: st("b", { lifecycle: "discarded", url: "https://pommu.example/" }) },
  { title: "読み込み中", column: col("c", "chiact"), name: "Chiact", status: st("c", { loading: true, url: "https://chiact.example/" }) },
  { title: "読み込み失敗", column: col("d", "x"), name: "X 趣味アカ", status: st("d", {}), failed: true },
  { title: "未ログイン", column: col("e", "x"), name: "新しいプロファイル", status: st("e", { url: "https://x.com/login" }) },
  { title: "新着あり", column: col("f", "pommu"), name: "Pommu", status: st("f", { new_items: 12, url: "https://pommu.example/" }) },
  { title: "自動更新", column: col("g", "pommu", { auto_refresh_secs: 300 }), name: "Pommu", status: st("g", { url: "https://pommu.example/" }) },
  { title: "使えない機能があるサイト", column: col("m", "mixi2", { auto_refresh_secs: 300 }), name: "mixi2", status: st("m", { url: "https://mixi.social/home" }) },
  { title: "URL を指定したカラム", column: col("w", "web", { home: "https://bsky.app/", auto_refresh_secs: 300 }), name: "bsky.app", status: st("w", { url: "https://bsky.app/login" }) },
  { title: "拡大率", column: col("z", "x", { zoom_percent: 125 }), name: "X 本アカ", status: st("z", { url: "https://x.com/i/bookmarks/all/some-long-folder-name-that-does-not-fit" }) },
  { title: "知らせ（URL をコピーしました）", column: col("h", "x"), name: "X 趣味アカ", status: st("h", {}), notice: { column: "h", message: "URL をコピーしました", failed: false } },
  { title: "知らせ（保存の失敗）", column: col("h2", "pommu"), name: "Pommu", status: st("h2", {}), notice: { column: "h2", message: "保存できませんでした：サーバーが 403 を返しました：100001_3fa5e628-8e6a-450e-8748-aa5dd3e8c6a9.png", failed: true } },
];

export function StatesGallery() {
  useEffect(() => {
    const t = new URLSearchParams(location.search).get("theme");
    applyTheme(t === "dark" ? "dark" : t === "light" ? "light" : "system");
  }, []);
  return (
    <div className="gallery">
      {CASES.map((c) => (
        <div key={c.title} className="gallery-cell">
          <div className="gallery-title">{c.title}</div>
          <div className="gallery-column">
            <ColumnFrame column={c.column} profileName={c.name} status={c.status} failed={c.failed} notice={c.notice} onApply={() => {}} onNavigate={() => {}} onPickIcon={() => {}} />
          </div>
        </div>
      ))}
    </div>
  );
}
