import { useCallback, type RefObject } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { Shell } from "../state/useShell";
import { useLayoutReport } from "../state/useLayoutReport";
import { getBackend } from "../ipc";
import { ColumnFrame } from "./ColumnFrame";

type Props = { shell: Shell; columns: Column[]; scroller: RefObject<HTMLElement | null>; visible: boolean };

/** 横に並ぶカラムの列。サイトの上のホイールはサイト内のスクロールに使うので、横スクロールはヘッダーの上のホイールで受ける */
export function Columns({ shell, columns, scroller, visible }: Props) {
  const { workspace, statuses, notices, progress, apply } = shell;
  useLayoutReport(scroller, columns.map((c) => `${c.id}:${c.width}`).join(","), visible);

  const onWheel = useCallback(
    (e: React.WheelEvent<HTMLElement>) => {
      if (!(e.target as Element).closest(".column-header")) return;
      scroller.current?.scrollBy({ left: e.deltaY || e.deltaX });
    },
    [scroller],
  );
  const navigate = useCallback(
    (id: ColumnId, action: Parameters<Awaited<ReturnType<typeof getBackend>>["navigate"]>[1]) =>
      void getBackend().then((b) => b.navigate(id, action)),
    [],
  );

  return (
    <div className="columns" ref={scroller as RefObject<HTMLDivElement>} onWheel={onWheel} hidden={!visible}>
      {columns.map((c, i) => (
        <ColumnFrame
          key={c.id}
          column={c}
          profileName={workspace?.profiles.find((p) => p.id === c.profile)?.name ?? ""}
          status={statuses[c.id]}
          notice={notices[c.id]}
          progress={progress[c.id]}
          onApply={(cmd) => void apply(cmd)}
          onNavigate={(a) => navigate(c.id, a)}
          onReorder={(from) => from && from !== c.id && void apply({ type: "move_column", id: from, to: i })}
        />
      ))}
    </div>
  );
}
