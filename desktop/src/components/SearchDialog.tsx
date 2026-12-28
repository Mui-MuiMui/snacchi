import { useEffect, useId, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import type { SiteId } from "../bindings/SiteId";
import { onSearchPage } from "../columnView";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { siteName } from "../theme";
import { SiteMark } from "./SiteMark";

/** 前に選んだもの。アプリを閉じるまで覚えておく */
export type SearchChoice = { off: SiteId[]; columns: Partial<Record<SiteId, string>> };

type Props = {
  /** 検索できるカラム */
  columns: Column[];
  profiles: Profile[];
  statuses: Record<string, ColumnStatus>;
  initial: SearchChoice;
  onSubmit: (query: string, columns: string[], choice: SearchChoice) => void;
  onClose: () => void;
};

/** 言葉を 1 回入れて、選んだサイトの検索のページを、それぞれのカラムで開く。同じサイトで開くのは 1 カラムだけ */
export function SearchDialog({ columns, profiles, statuses, initial, onSubmit, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [query, setQuery] = useState("");
  const [choice, setChoice] = useState(initial);
  const urlOf = (c: Column) => statuses[c.id]?.url ?? c.url;
  const sites = [...new Set(columns.map((c) => c.site))].map((site) => {
    const mine = columns.filter((c) => c.site === site);
    // 選んだことがなければ、検索に使っているカラムを優先する
    const picked = mine.find((c) => c.id === choice.columns[site]) ?? mine.find((c) => onSearchPage(urlOf(c))) ?? mine[0]!;
    return { site, mine, picked, on: !choice.off.includes(site) };
  });
  const targets = sites.filter((s) => s.on).map((s) => s.picked.id);
  const canSubmit = query.trim() !== "" && targets.length > 0;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.isComposing && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  const toggle = (site: SiteId, on: boolean) => setChoice((c) => ({ ...c, off: on ? c.off.filter((s) => s !== site) : [...c.off, site] }));
  const pick = (site: SiteId, id: string) => setChoice((c) => ({ ...c, columns: { ...c.columns, [site]: id } }));

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); if (canSubmit) onSubmit(query.trim(), targets, choice); }}>
        <h2 id={titleId}>{tr("まとめて検索", "Search sites")}</h2>
        <input type="search" className="text-input" aria-label={tr("検索キーワード", "Search for")} value={query} autoFocus onChange={(e) => setQuery(e.target.value)} />
        <div className="radio-list">
          {sites.map(({ site, mine, picked, on }) => (
            <div key={site} className="search-site">
              <label className="radio-row">
                <input type="checkbox" checked={on} onChange={(e) => toggle(site, e.target.checked)} />
                <SiteMark site={site} size={22} />
                <span>{siteName(site)}</span>
              </label>
              {on && mine.length > 1 && (
                <div className="search-columns" role="radiogroup" aria-label={tr(`${siteName(site)} のカラム`, `${siteName(site)} column`)}>
                  {mine.map((c) => (
                    <label key={c.id}>
                      <input type="radio" name={`search-${site}`} checked={c.id === picked.id} onChange={() => pick(site, c.id)} />
                      <span>{profiles.find((p) => p.id === c.profile)?.name}</span>
                      {/* 同じアカウントのカラムは名前で見分けられないので、いまのページを添える */}
                      {mine.filter((o) => o.profile === c.profile).length > 1 && <small>{urlOf(c).replace(/^https:\/\//, "").replace(/\/$/, "")}</small>}
                    </label>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={!canSubmit}>{tr("検索", "Search")}</button>
        </div>
      </form>
    </div>
  );
}
