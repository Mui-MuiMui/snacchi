import { useState } from "react";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { columnCount, freeName } from "../columnView";
import { plural, tr } from "../lang";
import { ConfirmDialog } from "./ConfirmDialog";
import { IconDown, IconUp } from "./Icons";

/** 設定の「カラムのセット」。追加、名前の変更、並べ替え、削除 */
export function SetsSection({ workspace, onApply }: { workspace: Workspace; onApply: (cmd: WorkspaceCommand) => void }) {
  const { sets, columns } = workspace;
  /** 名前を入力しているセットの ID。`new` は、これから追加するもの、`copy` は、今のセットをコピーして追加するもの */
  const [editing, setEditing] = useState<string | null>(null);
  const adding = editing === "new" || editing === "copy";
  const [deleting, setDeleting] = useState<ColumnSet | null>(null);
  const count = (id: string) => columns.filter((c) => c.set === id).length;
  const closing = deleting ? count(deleting.id) : 0;

  return (
    <section aria-labelledby="s-sets">
      <h2 id="s-sets">{tr("カラムのセット", "Column sets")}</h2>
      <ul className="profile-list">
        {sets.map((s, i) => (
          <li key={s.id} className="profile-row">
            {editing === s.id ? (
              <NameInput initial={s.name} onDone={(name) => { setEditing(null); if (name && name !== s.name) onApply({ type: "rename_set", id: s.id, name }); }} />
            ) : (
              <span className="profile-name"><span className="set-name">{s.name}</span></span>
            )}
            <span className="hint">{columnCount(count(s.id))}</span>
            {sets.length > 1 && (
              <>
                <button type="button" className="icon-button" aria-label={tr(`${s.name} を上へ移動`, `Move ${s.name} up`)} title={tr("上へ移動", "Move up")} disabled={i === 0} onClick={() => onApply({ type: "move_set", id: s.id, to: i - 1 })}><IconUp /></button>
                <button type="button" className="icon-button" aria-label={tr(`${s.name} を下へ移動`, `Move ${s.name} down`)} title={tr("下へ移動", "Move down")} disabled={i === sets.length - 1} onClick={() => onApply({ type: "move_set", id: s.id, to: i + 1 })}><IconDown /></button>
              </>
            )}
            <button type="button" className="secondary" onClick={() => setEditing(s.id)}>{tr("名前を変更", "Rename")}</button>
            {sets.length > 1 && <button type="button" className="secondary" onClick={() => setDeleting(s)}>{tr("削除", "Delete")}</button>}
          </li>
        ))}
        {adding && (
          <li className="profile-row">
            <NameInput initial={freeName(tr(`セット ${sets.length + 1}`, `Set ${sets.length + 1}`), sets)} onDone={(name) => { setEditing(null); if (name) onApply({ type: "add_set", name, copy_current: editing === "copy" }); }} />
          </li>
        )}
      </ul>
      {!adding && (
        <div className="chips">
          <button type="button" className="secondary" onClick={() => setEditing("new")}>{tr("セットを追加", "Add set")}</button>
          {count(workspace.current_set) > 0 && <button type="button" className="secondary" onClick={() => setEditing("copy")}>{tr("「", "Duplicate “")}<span className="set-name">{sets.find((s) => s.id === workspace.current_set)?.name}</span>{tr("」をコピーして追加", "”")}</button>}
        </div>
      )}
      {deleting && (
        <ConfirmDialog
          title={tr(`「${deleting.name}」を削除しますか？`, `Delete “${deleting.name}”?`)} text={closing ? tr(`このセットの ${closing} カラムも閉じます。入力中の文章があれば消えます。ログイン情報は残ります。`, `This also closes ${plural(closing, "column")} in this set. Any unsent text will be lost. You’ll stay logged in.`) : undefined} action={tr("削除", "Delete")}
          onConfirm={() => { onApply({ type: "delete_set", id: deleting.id }); setDeleting(null); }} onClose={() => setDeleting(null)}
        />
      )}
    </section>
  );
}

/** Enter か、欄を離れたときに決まる。Escape でやめる */
function NameInput({ initial, onDone }: { initial: string; onDone: (name: string | null) => void }) {
  const [name, setName] = useState(initial);
  return (
    <input
      className="text-input" autoFocus aria-label={tr("セット名", "Set name")} maxLength={64} value={name} onFocus={(e) => e.target.select()} onChange={(e) => setName(e.target.value)} onBlur={() => onDone(name.trim())}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") onDone(null);
      }}
    />
  );
}
