import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import type { UpdateState } from "../bindings/UpdateState";
import { countsNew, newsLabel, profileMono } from "../columnView";
import { tr } from "../lang";
import { IconBookmark, IconPaste, IconPlus, IconSearch, IconSettings } from "./Icons";
import { ColumnMark } from "./SiteMark";

/** カラムの場所に全面で出す画面 */
export type Pane = "settings" | "read_later" | null;

type Props = {
  columns: Column[];
  profiles: Profile[];
  statuses: Record<ColumnId, ColumnStatus>;
  pane: Pane;
  update: UpdateState;
  onJump: (id: ColumnId) => void;
  onAdd: () => void;
  /** 検索できるカラムがなければ undefined */
  onSearch: (() => void) | undefined;
  onOpenCopied: () => void;
  onReadLater: () => void;
  onSettings: () => void;
};

export function Sidebar({ columns, profiles, statuses, pane, update, onJump, onAdd, onSearch, onOpenCopied, onReadLater, onSettings }: Props) {
  const offered = update.type !== "none" && update.type !== "downloading";
  const settingsLabel = offered ? tr("設定（アプリの更新あり）", "Settings (update available)") : tr("設定", "Settings");
  const profileName = (id: string) => profiles.find((p) => p.id === id)?.name ?? "";
  return (
    <nav className="sidebar" aria-label={tr("カラム一覧", "Columns")}>
      <ul>
        {columns.map((c) => {
          const name = profileName(c.profile);
          const unread = (statuses[c.id]?.new_items ?? 0) > 0;
          return (
            <li key={c.id}>
              <button className="sidebar-column" type="button" onClick={() => onJump(c.id)} aria-label={countsNew(c.site) ? tr(`${name}（${newsLabel(c.site, unread)}）`, `${name} (${newsLabel(c.site, unread)})`) : name} title={name}>
                <ColumnMark column={c} size={28} />
                <span className="sidebar-profile" aria-hidden="true">{profileMono(name)}</span>
                {unread && <span className="sidebar-dot" aria-hidden="true" />}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="sidebar-actions">
        {update.type === "downloading" && <div className="sidebar-progress">{tr("更新中", "Updating")}<br />{update.percent}%</div>}
        <button className="sidebar-button sidebar-add" type="button" onClick={onAdd} aria-label={tr("カラムを追加", "Add column")} title={tr("カラムを追加", "Add column")}><IconPlus /></button>
        <button className="sidebar-button" type="button" data-action="search" onClick={onSearch} disabled={!onSearch} aria-label={tr("まとめて検索", "Search sites")} title={tr("まとめて検索", "Search sites")}><IconSearch /></button>
        <button className="sidebar-button" type="button" data-action="open" onClick={onOpenCopied} aria-label={tr("コピーした URL を開く", "Open copied URL")} title={tr("コピーした URL を開く", "Open copied URL")}><IconPaste /></button>
        <button className="sidebar-button" type="button" data-action="later" onClick={onReadLater} aria-label={tr("あとで見る", "Saved for later")} aria-pressed={pane === "read_later"} title={tr("あとで見る", "Saved for later")}><IconBookmark /></button>
        <button className="sidebar-button" type="button" data-action="settings" onClick={onSettings} aria-label={settingsLabel} aria-pressed={pane === "settings"} title={settingsLabel}>
          <IconSettings />
          {offered && <span className="sidebar-dot" aria-hidden="true" />}
        </button>
      </div>
    </nav>
  );
}
