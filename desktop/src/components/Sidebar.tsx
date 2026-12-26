import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import type { UpdateState } from "../bindings/UpdateState";
import { countLabel, countsNew, profileMono } from "../columnView";
import { IconPaste, IconPlus, IconSettings, IconUpdate } from "./Icons";
import { SiteMark } from "./SiteMark";

type Props = {
  columns: Column[];
  profiles: Profile[];
  statuses: Record<ColumnId, ColumnStatus>;
  settingsOpen: boolean;
  update: UpdateState;
  onJump: (id: ColumnId) => void;
  onAdd: () => void;
  onOpenCopied: () => void;
  onSettings: () => void;
  onUpdate: () => void;
};

export function Sidebar({ columns, profiles, statuses, settingsOpen, update, onJump, onAdd, onOpenCopied, onSettings, onUpdate }: Props) {
  const profileName = (id: string) => profiles.find((p) => p.id === id)?.name ?? "";
  return (
    <nav className="sidebar" aria-label="カラム一覧">
      <ul>
        {columns.map((c) => {
          const name = profileName(c.profile);
          const unread = (statuses[c.id]?.new_items ?? 0) > 0;
          return (
            <li key={c.id}>
              <button className="sidebar-column" type="button" onClick={() => onJump(c.id)} aria-label={countsNew(c.site) ? `${name}（${countLabel(c.site)}${unread ? "あり" : "なし"}）` : name} title={name}>
                <SiteMark site={c.site} home={c.home} size={28} />
                <span className="sidebar-profile" aria-hidden="true">{profileMono(name)}</span>
                {unread && <span className="sidebar-dot" aria-hidden="true" />}
              </button>
            </li>
          );
        })}
      </ul>
      <div className="sidebar-actions">
        {update.type !== "none" && <UpdateButton update={update} onClick={onUpdate} />}
        <button className="sidebar-button sidebar-add" type="button" onClick={onAdd} aria-label="カラムを追加" title="カラムを追加"><IconPlus /></button>
        <button className="sidebar-button" type="button" onClick={onOpenCopied} aria-label="コピーした URL を開く" title="コピーした URL を開く"><IconPaste /></button>
        <button className="sidebar-button" type="button" onClick={onSettings} aria-label="設定" aria-pressed={settingsOpen} title="設定"><IconSettings /></button>
      </div>
    </nav>
  );
}

function UpdateButton({ update, onClick }: { update: Exclude<UpdateState, { type: "none" }>; onClick: () => void }) {
  const busy = update.type === "downloading";
  const label = `${update.version} に更新`;
  return (
    <button className="sidebar-button" type="button" onClick={onClick} disabled={busy} aria-label={label} title={label}>
      {busy ? <span className="sidebar-percent">{update.percent}%</span> : <><IconUpdate /><span className="sidebar-dot" aria-hidden="true" /></>}
    </button>
  );
}
