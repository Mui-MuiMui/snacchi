import { useEffect, useId, useState } from "react";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { SetId } from "../bindings/SetId";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { columnPage, reusable, type Reusable } from "../columnView";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { ColumnMark, SiteMark } from "./SiteMark";

type Props = { workspace: Workspace; statuses: Record<string, ColumnStatus>; set: SetId; onSubmit: (cmds: WorkspaceCommand[]) => void; onNew: () => void; onClose: () => void };

const keyOf = (r: Reusable): string => r.column?.id ?? r.profile.id;

/** ほかのセットのカラムと、カラムを閉じたプロファイルから選んで、セットに入れる。ログインし直さなくてよい */
export function ReuseColumnsDialog({ workspace, statuses, set, onSubmit, onNew, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const groups = reusable(workspace, set);
  const name = workspace.sets.find((s) => s.id === set)?.name ?? "";
  const here = new Set(workspace.columns.filter((c) => c.set === set).map((c) => c.profile));
  const chosen = groups.flatMap((g) => g.items).filter((r) => picked.has(keyOf(r)));

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  const toggle = (key: string) => {
    const next = new Set(picked);
    if (!next.delete(key)) next.add(key);
    setPicked(next);
  };
  const submit = () => onSubmit(chosen.map(({ column, profile }) => (column ? { type: "copy_column_to_set", id: column.id, set } : { type: "add_column", site: profile.site, profile: profile.id, set })));

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); if (chosen.length) submit(); }}>
        <h2 id={titleId}>{workspace.sets.length > 1 ? tr(`「${name}」にカラムを追加`, `Add columns to “${name}”`) : tr("カラムを追加", "Add columns")}</h2>
        <div className="reuse-groups">
          {groups.map((g, i) => (
            <fieldset key={g.set?.id ?? ""}>
              <legend className="set-name">{g.set ? g.set.name : tr("カラムのないプロファイル", "Profiles with no columns")}</legend>
              <div className="radio-list">
                {g.items.map((r, j) => (
                  <label key={keyOf(r)} className="column-choice">
                    <input type="checkbox" checked={picked.has(keyOf(r))} onChange={() => toggle(keyOf(r))} autoFocus={i === 0 && j === 0} />
                    {r.column ? <ColumnMark column={r.column} size={28} /> : <SiteMark site={r.profile.site} size={28} />}
                    <span className="column-choice-text">
                      <span>{r.profile.name}</span>
                      {r.column && <small>{columnPage(r.column, statuses)}</small>}
                    </span>
                    {here.has(r.profile.id) && <span className="hint">{tr("このセットにもあります", "Also in this set")}</span>}
                  </label>
                ))}
              </div>
            </fieldset>
          ))}
        </div>
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={onNew}>{tr("新しいカラム", "New column")}</button>
          <span className="spacer" />
          <button type="button" className="secondary plain" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={chosen.length === 0}>{tr("追加", "Add")}</button>
        </div>
      </form>
    </div>
  );
}
