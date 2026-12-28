import { useEffect, useId, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import { onSearchPage } from "../columnView";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { SitePicker, useSiteChoice, type SiteChoice } from "./SitePicker";

type Props = {
  /** 検索できるカラム */
  columns: Column[];
  profiles: Profile[];
  statuses: Record<string, ColumnStatus>;
  initial: SiteChoice;
  onSubmit: (query: string, columns: string[], choice: SiteChoice) => void;
  onClose: () => void;
};

/** 言葉を 1 回入れて、選んだサイトの検索のページを、それぞれのカラムで開く。同じサイトで開くのは 1 カラムだけ */
export function SearchDialog({ columns, profiles, statuses, initial, onSubmit, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [query, setQuery] = useState("");
  const sites = useSiteChoice(columns, statuses, initial, onSearchPage); // 検索に使っているカラムを優先する
  const canSubmit = query.trim() !== "" && sites.targets.length > 0;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.isComposing && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); if (canSubmit) onSubmit(query.trim(), sites.targets, sites.choice); }}>
        <h2 id={titleId}>{tr("まとめて検索", "Search sites")}</h2>
        <input type="search" className="text-input" aria-label={tr("検索キーワード", "Search for")} value={query} autoFocus onChange={(e) => setQuery(e.target.value)} />
        <SitePicker choice={sites} profiles={profiles} statuses={statuses} />
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={!canSubmit}>{tr("検索", "Search")}</button>
        </div>
      </form>
    </div>
  );
}
