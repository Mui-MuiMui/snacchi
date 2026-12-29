import { useLayoutEffect, useRef, useState, type Ref } from "react";
import type { LaterTag } from "../../bindings/LaterTag";
import { tr } from "../../lang";
import { IconMore, IconPencil } from "../Icons";
import { tagStyle } from "./TagChip";

type Props = {
  tags: LaterTag[];
  counts: Map<string, number>;
  total: number;
  untaggedCount: number;
  selected: string[];
  untagged: boolean;
  onAll: () => void;
  onUntagged: () => void;
  onToggle: (id: string) => void;
  onEdit: () => void;
  editRef: Ref<HTMLButtonElement>;
};

/** タグのタブの列。1 行に入りきらないタグは「…」にまとめる。選んでいるタグは、隠れる位置でも出す */
export function TagBar({ tags, counts, total, untaggedCount, selected, untagged, onAll, onUntagged, onToggle, onEdit, editRef }: Props) {
  const row = useRef<HTMLDivElement>(null);
  const measure = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  // 幅が変わったら描き直して、下で測り直す
  const [, setWidth] = useState(0);
  const [fit, setFit] = useState<string[] | null>(null);

  useLayoutEffect(() => {
    const el = row.current!;
    const observer = new ResizeObserver(() => setWidth(el.clientWidth));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // 幅を測る用の列から、入るぶんを決める
  useLayoutEffect(() => {
    const gap = parseFloat(getComputedStyle(measure.current!).columnGap) || 0;
    const widths = [...measure.current!.children].map((c) => (c as HTMLElement).offsetWidth + gap);
    // 先頭の 2 つは「すべて」「タグなし」、最後の 2 つは「…」と編集
    const [all = 0, none = 0] = widths;
    const [more = 0, edit = 0] = widths.slice(-2);
    const sizes = new Map(tags.map((t, i) => [t.id, widths[i + 2] ?? 0]));
    // 端数の切り捨てで 1 行に入らなくならないように、1 px 余らせる
    let room = row.current!.clientWidth + gap - 1 - all - none - edit;
    let next = tags.map((t) => t.id);
    if (next.reduce((sum, id) => sum + sizes.get(id)!, 0) > room) {
      room -= more + selected.reduce((sum, id) => sum + (sizes.get(id) ?? 0), 0);
      const shown = new Set(selected);
      for (const id of next) {
        if (shown.has(id)) continue;
        room -= sizes.get(id)!;
        if (room < 0) break;
        shown.add(id);
      }
      next = next.filter((id) => shown.has(id));
    }
    if (next.join() !== fit?.join()) setFit(next);
  });

  const overflowing = fit !== null && fit.length < tags.length;
  const shown = open || fit === null ? tags : tags.filter((t) => fit.includes(t.id));
  const tab = (key: string, label: string, count: number, pressed: boolean, onClick: () => void, tag?: LaterTag) => (
    <button key={key} type="button" className="later-tab" style={tag && tagStyle(tag)} aria-pressed={pressed} onClick={onClick}>
      <span>{label}</span><small>{count}</small>
    </button>
  );
  const fixed = [
    tab("all", tr("すべて", "All"), total, selected.length === 0 && !untagged, onAll),
    tab("untagged", tr("タグなし", "Untagged"), untaggedCount, untagged, onUntagged),
  ];
  const tagTab = (t: LaterTag) => tab(t.id, t.name, counts.get(t.id) ?? 0, selected.includes(t.id), () => onToggle(t.id), t);
  const more = (
    <button type="button" className="later-tab later-more" aria-expanded={open} aria-label={tr("すべてのタグ", "All tags")} title={tr("すべてのタグ", "All tags")} onClick={() => setOpen(!open)}><IconMore /></button>
  );
  const editLabel = tr("タグの編集", "Edit tags");

  return (
    <div className="later-tagbar">
      <div ref={row} className="later-tabs" data-open={open || undefined} role="group" aria-label={tr("タグで絞り込み", "Filter by tag")}>
        {fixed}
        {shown.map(tagTab)}
        {(overflowing || open) && more}
        <button ref={editRef} type="button" className="icon-button later-edit" onClick={onEdit} aria-label={editLabel} title={editLabel}><IconPencil /></button>
      </div>
      <div ref={measure} className="later-tabs later-measure" aria-hidden="true">
        {fixed}
        {tags.map(tagTab)}
        {more}
        <span className="icon-button later-edit" />
      </div>
    </div>
  );
}
