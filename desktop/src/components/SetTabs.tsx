import type { Column } from "../bindings/Column";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import { tr } from "../lang";

type Props = { sets: ColumnSet[]; current: string; columns: Column[]; statuses: Record<string, ColumnStatus>; onSwitch: (id: string) => void };

/** カラムのセットの切り替え。セットが 1 つだけのときは出さない（`App`） */
export function SetTabs({ sets, current, columns, statuses, onSwitch }: Props) {
  return (
    <nav className="set-tabs" aria-label={tr("カラムのセット", "Column sets")}>
      {sets.map((s) => {
        const unread = s.id !== current && columns.some((c) => c.set === s.id && (statuses[c.id]?.new_items ?? 0) > 0);
        return (
          <button key={s.id} type="button" className="set-tab" aria-current={s.id === current} aria-label={unread ? tr(`${s.name}（新着あり）`, `${s.name} (new posts)`) : undefined} title={s.name} onClick={() => onSwitch(s.id)}>
            <span className="set-tab-name">{s.name}</span>
            {unread && <span className="set-tab-dot" aria-hidden="true" />}
          </button>
        );
      })}
    </nav>
  );
}
