import { useState } from "react";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { freeName } from "../columnView";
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
      <h2 id="s-sets">カラムのセット</h2>
      <ul className="profile-list">
        {sets.map((s, i) => (
          <li key={s.id} className="profile-row">
            {editing === s.id ? (
              <NameInput initial={s.name} onDone={(name) => { setEditing(null); if (name && name !== s.name) onApply({ type: "rename_set", id: s.id, name }); }} />
            ) : (
              <span className="profile-name"><span className="set-name">{s.name}</span></span>
            )}
            <span className="hint">{count(s.id)} カラム</span>
            {sets.length > 1 && (
              <>
                <button type="button" className="icon-button" aria-label={`${s.name} を上へ移動`} title="上へ移動" disabled={i === 0} onClick={() => onApply({ type: "move_set", id: s.id, to: i - 1 })}><IconUp /></button>
                <button type="button" className="icon-button" aria-label={`${s.name} を下へ移動`} title="下へ移動" disabled={i === sets.length - 1} onClick={() => onApply({ type: "move_set", id: s.id, to: i + 1 })}><IconDown /></button>
              </>
            )}
            <button type="button" className="secondary" onClick={() => setEditing(s.id)}>名前を変更</button>
            {sets.length > 1 && <button type="button" className="secondary" onClick={() => setDeleting(s)}>削除</button>}
          </li>
        ))}
        {adding && (
          <li className="profile-row">
            <NameInput initial={freeName(`セット ${sets.length + 1}`, sets)} onDone={(name) => { setEditing(null); if (name) onApply({ type: "add_set", name, copy_current: editing === "copy" }); }} />
          </li>
        )}
      </ul>
      {!adding && (
        <div className="chips">
          <button type="button" className="secondary" onClick={() => setEditing("new")}>セットを追加</button>
          {count(workspace.current_set) > 0 && <button type="button" className="secondary" onClick={() => setEditing("copy")}>「<span className="set-name">{sets.find((s) => s.id === workspace.current_set)?.name}</span>」をコピーして追加</button>}
        </div>
      )}
      {deleting && (
        <ConfirmDialog
          title={`「${deleting.name}」を削除しますか？`} text={closing ? `このセットの ${closing} カラムも閉じます。入力中の文章があれば消えます。ログイン情報は残ります。` : undefined} action="削除"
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
      className="text-input" autoFocus aria-label="セット名" maxLength={64} value={name} onFocus={(e) => e.target.select()} onChange={(e) => setName(e.target.value)} onBlur={() => onDone(name.trim())}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") onDone(null);
      }}
    />
  );
}
