import { useEffect, useRef, useState } from "react";
import type { LaterTag } from "../../bindings/LaterTag";
import type { TagColor } from "../../bindings/TagColor";
import type { TagEdit } from "../../bindings/TagEdit";
import { tr } from "../../lang";
import { tagName } from "../../laterFilter";
import { TAG_COLORS } from "../../theme";
import { ConfirmDialog } from "../ConfirmDialog";
import { IconClose, IconGrip } from "../Icons";
import { TagForm } from "./TagForm";

const duplicate = () => tr("同じ名前のタグがあります", "A tag with this name already exists");

const colorName = (color: TagColor | null): string => {
  const names: Record<TagColor, string> = {
    red: tr("赤", "Red"), orange: tr("オレンジ", "Orange"), yellow: tr("黄", "Yellow"), green: tr("緑", "Green"),
    teal: tr("青緑", "Teal"), blue: tr("青", "Blue"), purple: tr("紫", "Purple"), pink: tr("ピンク", "Pink"),
  };
  return color ? names[color] : tr("色なし", "No color");
};

type Props = {
  /** 画面に出す順 */
  tags: LaterTag[];
  counts: Map<string, number>;
  manual: boolean;
  onSort: (manual: boolean) => void;
  onReorder: (order: string[]) => void;
  onEdit: (edit: TagEdit) => void;
};

export function TagEditor({ tags, counts, manual, onSort, onReorder, onEdit }: Props) {
  const list = useRef<HTMLUListElement>(null);
  const [dragging, setDragging] = useState<{ id: string; order: string[] } | null>(null);
  const [removing, setRemoving] = useState<LaterTag | null>(null);
  const ids = tags.map((t) => t.id);
  const order = dragging?.order ?? ids;

  const moved = (from: string[], id: string, to: number): string[] => {
    const next = from.filter((x) => x !== id);
    next.splice(Math.max(0, Math.min(to, next.length)), 0, id);
    return next;
  };

  const drag = (id: string) => {
    let next = ids;
    setDragging({ id, order: next });
    const move = (e: PointerEvent) => {
      const rows = [...list.current!.children] as HTMLElement[];
      // ほかの行のうち、ポインタより上に中心があるものの数が、移す先
      const to = rows.filter((row) => {
        const r = row.getBoundingClientRect();
        return row.dataset.id !== id && r.top + r.height / 2 < e.clientY;
      }).length;
      next = moved(next, id, to);
      setDragging({ id, order: next });
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      setDragging(null);
      if (next.join() !== ids.join()) onReorder(next);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  // 並べ替えで行が動くと、取っ手から入力先が外れることがあるので戻す
  const keyed = useRef<string | null>(null);
  useEffect(() => {
    if (!keyed.current) return;
    list.current?.querySelector<HTMLElement>(`[data-id="${keyed.current}"] .later-grip`)?.focus();
    keyed.current = null;
  });
  const step = (id: string, by: number) => {
    const next = moved(ids, id, ids.indexOf(id) + by);
    if (next.join() === ids.join()) return;
    keyed.current = id;
    onReorder(next);
  };

  const removingCount = removing ? counts.get(removing.id) ?? 0 : 0;
  return (
    <div className="later-editor">
      <div className="segmented" role="radiogroup" aria-label={tr("並べ方", "Order")}>
        <button type="button" role="radio" aria-checked={!manual} onClick={() => onSort(false)}>{tr("最近使った順", "Recently used")}</button>
        <button type="button" role="radio" aria-checked={manual} onClick={() => onSort(true)}>{tr("手動", "Manual")}</button>
      </div>
      <ul ref={list} className="later-rows">
        {order.map((id) => {
          const tag = tags.find((t) => t.id === id)!;
          return (
            <li key={id} data-id={id} data-dragging={dragging?.id === id || undefined}>
              {manual && (
                <button
                  type="button" className="icon-button later-grip" aria-label={tr(`${tag.name} を並べ替え（上下キー）`, `Move ${tag.name} (up and down keys)`)} title={tr("並べ替え", "Reorder")}
                  onPointerDown={(e) => { if (e.button === 0) { e.preventDefault(); drag(id); } }}
                  onKeyDown={(e) => {
                    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                    e.preventDefault();
                    step(id, e.key === "ArrowUp" ? -1 : 1);
                  }}
                ><IconGrip /></button>
              )}
              <NameField tag={tag} tags={tags} onRename={(name) => onEdit({ type: "rename", id, name })} />
              <fieldset className="later-colors">
                <legend>{tr(`${tag.name} の色`, `Color of ${tag.name}`)}</legend>
                {[null, ...TAG_COLORS].map((color) => (
                  <input
                    key={color ?? "none"} type="radio" name={`color-${id}`} checked={tag.color === color} aria-label={colorName(color)} title={colorName(color)}
                    data-none={!color || undefined} style={color ? { background: `var(--tag-${color})` } : undefined}
                    onChange={() => onEdit({ type: "set_color", id, color })}
                  />
                ))}
              </fieldset>
              <button type="button" className="icon-button" aria-label={tr(`${tag.name} を削除`, `Delete ${tag.name}`)} title={tr("削除", "Delete")} onClick={() => setRemoving(tag)}><IconClose /></button>
            </li>
          );
        })}
      </ul>
      <TagForm
        error={(name) => (tags.some((t) => t.name === name) ? duplicate() : null)}
        onAdd={(name) => {
          if (tags.some((t) => t.name === name)) return false;
          onEdit({ type: "create", name, post: null });
          return true;
        }}
      />
      {removing && (
        <ConfirmDialog
          title={tr(`「${removing.name}」を削除しますか？`, `Delete “${removing.name}”?`)}
          text={removingCount > 0 ? tr(`付けている ${removingCount} 件の投稿は残ります`, removingCount === 1 ? "The post that has this tag stays in your list" : `The ${removingCount} posts that have this tag stay in your list`) : undefined}
          action={tr("削除", "Delete")} danger onClose={() => setRemoving(null)}
          onConfirm={() => { onEdit({ type: "remove", id: removing.id }); setRemoving(null); }}
        />
      )}
    </div>
  );
}

/** 名前の入力。Enter か、入力先が離れたときに確定する */
function NameField({ tag, tags, onRename }: { tag: LaterTag; tags: LaterTag[]; onRename: (name: string) => void }) {
  const [draft, setDraft] = useState(tag.name);
  const [taken, setTaken] = useState(false);
  useEffect(() => setDraft(tag.name), [tag.name]);
  const commit = () => {
    const name = tagName(draft);
    const used = tags.some((t) => t.id !== tag.id && t.name === name);
    setTaken(used);
    if (used) return;
    if (name && name !== tag.name) onRename(name);
    else setDraft(tag.name);
  };
  return (
    <span className="later-name-field">
      <input
        className="text-input" value={draft} aria-label={tr("タグの名前", "Tag name")} aria-invalid={taken}
        onChange={(e) => { setDraft(e.target.value); setTaken(false); }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter") commit();
          if (e.key === "Escape") { setDraft(tag.name); setTaken(false); }
        }}
      />
      {taken && <span className="field-error" role="alert">{duplicate()}</span>}
    </span>
  );
}
