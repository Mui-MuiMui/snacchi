import { Fragment, useCallback, useRef, useState, type RefObject } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { Shell } from "../state/useShell";
import { useColumnScroll } from "../state/useColumnScroll";
import { useColumnIcon } from "../state/useColumnIcon";
import { useLayoutReport } from "../state/useLayoutReport";
import { clampColumnWidth, refreshesOften } from "../columnView";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import { ColumnFrame } from "./ColumnFrame";

type Props = { shell: Shell; columns: Column[]; scroller: RefObject<HTMLElement | null>; visible: boolean; active: ColumnId | undefined; onActivate: (id: ColumnId) => void };

/** これだけ動かすまでは、ヘッダーを押しただけ（メニューのボタンなど）として扱う */
const DRAG_START_PX = 5;

/**
 * 横に並ぶカラムの列。横スクロールは、ヘッダーの上のホイールと、サイトの上の横のホイール（`scroll_columns`）で受ける。
 * 幅変更と並べ替えのドラッグは、HTML5 のドラッグ＆ドロップではなくポインタイベントで作る（Tauri の Windows では
 * `dragDropEnabled` が既定で有効で、HTML5 のドラッグが WebView に届かない）。ポインタをキャプチャするので、
 * サイトの WebView（別の HWND）の上に出ても、離すまでイベントを受け続ける。
 */
export function Columns({ shell, columns, scroller, visible, active, onActivate }: Props) {
  const { workspace, statuses, notices, closeNotice, progress, apply } = shell;
  const [live, setLive] = useState<{ id: string; px: number } | null>(null);
  const [reorder, setReorder] = useState<{ id: string; to: number } | null>(null);
  const start = useRef<{ x: number; started: boolean } | null>(null);
  const move = useRef<((ev: React.PointerEvent<HTMLElement>) => void) | null>(null);
  useLayoutReport(scroller, columns.map((c) => `${c.id}:${c.width_px}`).join(","), visible);

  const pickIcon = useColumnIcon(apply, shell.showNotice);
  const scrollColumns = useColumnScroll(scroller);
  const onWheel = useCallback(
    (e: React.WheelEvent<HTMLElement>) => {
      if (!(e.target as Element).closest(".column-header")) return;
      scrollColumns(e.deltaY || e.deltaX);
    },
    [scrollColumns],
  );
  const navigate = useCallback(
    (id: ColumnId, action: Parameters<Awaited<ReturnType<typeof getBackend>>["navigate"]>[1]) =>
      void getBackend().then((b) => b.navigate(id, action)),
    [],
  );

  const grab = (c: Column, e: React.PointerEvent<HTMLElement>, onMove: (px: number) => void) => {
    const startX = e.clientX;
    const startW = live?.id === c.id ? live.px : c.width_px;
    return (ev: React.PointerEvent<HTMLElement>) => onMove(clampColumnWidth(startW + ev.clientX - startX));
  };
  const resizer = (c: Column) => {
    return {
      onPointerDown: (e: React.PointerEvent<HTMLElement>) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        move.current = grab(c, e, (px) => setLive({ id: c.id, px }));
        setLive({ id: c.id, px: c.width_px });
      },
      onPointerMove: (e: React.PointerEvent<HTMLElement>) => move.current?.(e),
      onPointerUp: (e: React.PointerEvent<HTMLElement>) => {
        if (!move.current) return;
        move.current(e);
        move.current = null;
        setLive((l) => {
          if (l && l.px !== c.width_px) void apply({ type: "set_column_width", id: c.id, width_px: l.px });
          return null;
        });
      },
      onPointerCancel: () => { move.current = null; setLive(null); },
    };
  };

  /** ポインタの x から、持ち上げたカラムを入れる位置（外した後の並びでの添字）を求める */
  const dropIndex = (id: string, x: number) => {
    const others = [...(scroller.current?.querySelectorAll<HTMLElement>("[data-column]") ?? [])].filter((el) => el.dataset.column !== id);
    return others.filter((el) => {
      const r = el.getBoundingClientRect();
      return r.left + r.width / 2 < x;
    }).length;
  };
  const titleProps = (c: Column): React.HTMLAttributes<HTMLDivElement> => ({
    onPointerDown: (e) => {
      if (e.button !== 0 || (e.target as Element).closest("button")) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      start.current = { x: e.clientX, started: false };
    },
    onPointerMove: (e) => {
      const s = start.current;
      if (!s) return;
      if (!s.started && Math.abs(e.clientX - s.x) < DRAG_START_PX) return;
      s.started = true;
      setReorder({ id: c.id, to: dropIndex(c.id, e.clientX) });
    },
    onPointerUp: (e) => {
      const s = start.current;
      start.current = null;
      if (!s?.started) return;
      const to = dropIndex(c.id, e.clientX);
      setReorder(null);
      if (to !== columns.findIndex((x) => x.id === c.id)) void apply({ type: "move_column", id: c.id, to });
    },
    onPointerCancel: () => { start.current = null; setReorder(null); },
  });

  const others = reorder ? columns.filter((c) => c.id !== reorder.id) : [];
  const dropTarget = reorder && others.length ? (reorder.to < others.length ? { id: others[reorder.to]!.id, side: "before" as const } : { id: others[others.length - 1]!.id, side: "after" as const }) : null;

  return (
    <div className="columns" ref={scroller as RefObject<HTMLDivElement>} onWheel={onWheel} hidden={!visible}>
      {columns.map((c) => (
        <Fragment key={c.id}>
          <ColumnFrame
            column={c}
            active={c.id === active}
            onActivate={() => onActivate(c.id)}
            otherSets={(workspace?.sets ?? []).filter((s) => s.id !== c.set)}
            profileName={workspace?.profiles.find((p) => p.id === c.profile)?.name ?? ""}
            refreshesOften={refreshesOften(c, workspace?.columns ?? [])}
            status={statuses[c.id]}
            notice={notices[c.id]}
            onCloseNotice={() => closeNotice(c.id)}
            progress={progress[c.id]}
            widthPx={live?.id === c.id ? live.px : undefined}
            drag={{ state: reorder?.id === c.id ? "dragging" : undefined, drop: dropTarget?.id === c.id ? dropTarget.side : undefined }}
            titleProps={titleProps(c)}
            onApply={(cmd) => void apply(cmd)}
            onNavigate={(a) => navigate(c.id, a)}
            onPickIcon={(from) => pickIcon(c.id, from)}
          />
          <div className="column-resizer" role="separator" aria-orientation="vertical" aria-label={tr("幅を変更", "Resize column")} data-active={live?.id === c.id ? "" : undefined} {...resizer(c)} />
        </Fragment>
      ))}
    </div>
  );
}
