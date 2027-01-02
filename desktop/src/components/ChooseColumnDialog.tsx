import { useEffect, useId } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { ColumnMark } from "./SiteMark";

type Props = { reason: string | null; columns: Column[]; profiles: Profile[]; statuses: Record<string, ColumnStatus>; onPick: (column: string) => void; onClose: () => void };

/** URL を開くカラムを選ぶ。`reason` は、起動するときに指定されたカラムで開けなかった理由。指定を直せるように、ID も見せる */
export function ChooseColumnDialog({ reason, columns, profiles, statuses, onPick, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const reasonId = useId();
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} aria-describedby={reason ? reasonId : undefined}>
        <h2 id={titleId}>{tr("開くカラム", "Open in")}</h2>
        {reason && <p id={reasonId}>{reason}</p>}
        <div className="radio-list">
          {columns.map((c, i) => (
            <button key={c.id} type="button" className="column-choice" onClick={() => onPick(c.id)} autoFocus={i === 0}>
              <ColumnMark column={c} size={28} />
              <span className="column-choice-text">
                <span>{profiles.find((p) => p.id === c.profile)?.name}</span>
                {/* 同じアカウントのカラムは名前で見分けられないので、いまのページを添える */}
                {columns.filter((o) => o.profile === c.profile).length > 1 && <small>{(statuses[c.id]?.url ?? c.url).replace(/^https:\/\//, "").replace(/\/$/, "")}</small>}
              </span>
              {reason && <span className="hint">{`ID: ${c.id}`}</span>}
            </button>
          ))}
        </div>
        <div className="dialog-actions">
          <button type="button" className="secondary plain" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
        </div>
      </div>
    </div>
  );
}
