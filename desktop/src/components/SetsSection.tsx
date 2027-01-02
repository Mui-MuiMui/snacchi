import { Fragment, useEffect, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { columnCount, columnPage, freeName } from "../columnView";
import { plural, tr } from "../lang";
import { ConfirmDialog } from "./ConfirmDialog";
import { IconClose, IconCopy, IconDown, IconLayers, IconUp } from "./Icons";
import { ColumnMark } from "./SiteMark";

type Props = { workspace: Workspace; statuses: Record<string, ColumnStatus>; onApply: (cmd: WorkspaceCommand) => void; onAddTo: (set: string) => void };

/** 設定の「カラムのセット」。追加、名前の変更、並べ替え、削除と、セットの中のカラムの入れ替え */
export function SetsSection({ workspace, statuses, onApply, onAddTo }: Props) {
  const { sets, columns } = workspace;
  /** 名前を入力しているセットの ID。`new` は、これから追加するもの、`copy` は、今のセットをコピーして追加するもの */
  const [editing, setEditing] = useState<string | null>(null);
  const adding = editing === "new" || editing === "copy";
  const [deleting, setDeleting] = useState<ColumnSet | null>(null);
  /** 編集しているセットの ID */
  const [opened, setOpened] = useState<string | null>(null);
  const count = (id: string) => columns.filter((c) => c.set === id).length;
  const closing = deleting ? count(deleting.id) : 0;

  return (
    <section aria-labelledby="s-sets">
      <h2 id="s-sets"><IconLayers />{tr("カラムのセット", "Column sets")}</h2>
      <ul className="profile-list">
        {sets.map((s, i) => (
          <Fragment key={s.id}>
          <li className="profile-row">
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
            <button type="button" className="secondary" aria-expanded={opened === s.id} aria-label={tr(`${s.name} を編集`, `Edit ${s.name}`)} onClick={() => setOpened(opened === s.id ? null : s.id)}>{tr("編集", "Edit")}{opened === s.id ? <IconUp /> : <IconDown />}</button>
          </li>
          {opened === s.id && <li><SetColumns workspace={workspace} statuses={statuses} set={s} onApply={onApply} onAdd={() => onAddTo(s.id)} onRename={() => setEditing(s.id)} onDelete={sets.length > 1 ? () => setDeleting(s) : undefined} /></li>}
          </Fragment>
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
          title={tr(`「${deleting.name}」を削除しますか？`, `Delete “${deleting.name}”?`)} text={closing ? tr(`このセットの ${closing} カラムも閉じます。入力中の文章があれば消えます。ログイン情報は残ります。`, `This also closes ${plural(closing, "column")} in this set. Any unsent text will be lost. You’ll stay logged in.`) : undefined} action={tr("削除", "Delete")} danger
          onConfirm={() => { onApply({ type: "delete_set", id: deleting.id }); setDeleting(null); setOpened(null); }} onClose={() => setDeleting(null)}
        />
      )}
    </section>
  );
}

/** 閉じたままの矢印キーは、選び終わる前に値が変わり、カラムが隣のセットに移ってしまう。先に一覧を開く */
function openWithArrow(e: React.KeyboardEvent<HTMLSelectElement>) {
  if ((e.key !== "ArrowDown" && e.key !== "ArrowUp") || e.currentTarget.matches(":open")) return;
  e.preventDefault();
  e.currentTarget.showPicker();
}

/** カラムの ID。押すと、起動するときの指定（`snacchi.exe --column c2 <URL>`）に貼れる形でコピーする */
function ColumnIdButton({ id, name }: { id: string; name: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = window.setTimeout(() => setCopied(false), 2000);
    return () => window.clearTimeout(t);
  }, [copied]);
  const option = `--column ${id}`;
  return (
    <button type="button" className="column-id" aria-label={tr(`${name} の「${option}」をコピー`, `Copy “${option}” for ${name}`)} title={tr(`「${option}」をコピー`, `Copy “${option}”`)} onClick={() => void navigator.clipboard.writeText(option).then(() => setCopied(true))}>
      <span role="status">{copied ? tr("コピーしました", "Copied") : `ID: ${id}`}</span>
      <IconCopy />
    </button>
  );
}

/** 1 つのセットの中身。カラムの追加、並べ替え、別のセットへの移動、閉じると、セットの名前の変更と削除 */
function SetColumns({ workspace, statuses, set, onApply, onAdd, onRename, onDelete }: { workspace: Workspace; statuses: Record<string, ColumnStatus>; set: ColumnSet; onApply: (cmd: WorkspaceCommand) => void; onAdd: () => void; onRename: () => void; onDelete?: () => void }) {
  const { sets, profiles } = workspace;
  const columns = workspace.columns.filter((c) => c.set === set.id);
  const [closing, setClosing] = useState<Column | null>(null);
  const nameOf = (c: Column) => profiles.find((p) => p.id === c.profile)?.name ?? "";
  return (
    <div className="set-columns" role="group" aria-label={set.name}>
      {columns.length === 0 && <div className="hint">{tr("カラムがありません", "No columns")}</div>}
      <ul className="setting-columns">
        {columns.map((c, i) => {
          const name = nameOf(c);
          return (
            <li key={c.id}>
              <span className="setting-column-name">
                <ColumnMark column={c} size={18} />
                <span className="column-choice-text"><span>{name}</span><small>{columnPage(c, statuses)}</small></span>
              </span>
              <ColumnIdButton id={c.id} name={name} />
              {sets.length > 1 && (
                <select aria-label={tr(`${name} のセット`, `Set for ${name}`)} value={set.id} onKeyDown={openWithArrow} onChange={(e) => onApply({ type: "move_column_to_set", id: c.id, set: e.target.value })}>
                  {sets.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                </select>
              )}
              <button type="button" className="icon-button" aria-label={tr(`${name} を上へ移動`, `Move ${name} up`)} title={tr("上へ移動", "Move up")} disabled={i === 0} onClick={() => onApply({ type: "move_column", id: c.id, to: i - 1 })}><IconUp /></button>
              <button type="button" className="icon-button" aria-label={tr(`${name} を下へ移動`, `Move ${name} down`)} title={tr("下へ移動", "Move down")} disabled={i === columns.length - 1} onClick={() => onApply({ type: "move_column", id: c.id, to: i + 1 })}><IconDown /></button>
              <button type="button" className="icon-button" aria-label={tr(`${name} を閉じる`, `Close ${name}`)} title={tr("このカラムを閉じる", "Close column")} onClick={() => setClosing(c)}><IconClose /></button>
            </li>
          );
        })}
      </ul>
      <div className="chips">
        <button type="button" className="secondary" onClick={onAdd}>{tr("カラムを追加", "Add column")}</button>
        <span className="spacer" />
        <button type="button" className="secondary" onClick={onRename}>{tr("名前を変更", "Rename")}</button>
        {onDelete && <button type="button" className="danger" onClick={onDelete}>{tr("セットを削除", "Delete set")}</button>}
      </div>
      {closing && (
        <ConfirmDialog
          title={tr(`「${nameOf(closing)}」のカラムを閉じますか？`, `Close the “${nameOf(closing)}” column?`)} text={tr("入力中の文章があれば消えます。ログイン情報は残ります。", "Any unsent text will be lost. You’ll stay logged in.")} action={tr("閉じる", "Close")} danger
          onConfirm={() => { onApply({ type: "remove_column", id: closing.id }); setClosing(null); }} onClose={() => setClosing(null)}
        />
      )}
    </div>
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
