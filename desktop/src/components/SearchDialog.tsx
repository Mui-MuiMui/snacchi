import { useEffect, useId, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import { onSearchPage } from "../columnView";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { siteName } from "../theme";
import { SiteMark } from "./SiteMark";

/** 利用者が選んだり外したりしたカラム。アプリを閉じるまで覚えておく。記録にないカラムは、はじめの選び方に従う */
export type SearchChoice = Record<string, boolean>;

type Props = {
  /** 検索できるカラム */
  columns: Column[];
  profiles: Profile[];
  statuses: Record<string, ColumnStatus>;
  initial: SearchChoice;
  onSubmit: (query: string, columns: string[], choice: SearchChoice) => void;
  onClose: () => void;
};

/** 言葉を 1 回入れて、選んだカラムで、それぞれのサイトの検索のページを開く */
export function SearchDialog({ columns, profiles, statuses, initial, onSubmit, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [query, setQuery] = useState("");
  const [choice, setChoice] = useState(initial);
  const urlOf = (c: Column) => statuses[c.id]?.url ?? c.url;
  const sites = [...new Set(columns.map((c) => c.site))].map((site) => {
    const mine = columns.filter((c) => c.site === site);
    // はじめに選んでおくのは、アカウントごとに 1 つ（同じアカウントで同じ検索を繰り返さないため）。検索に使っているカラムを優先する（決まりは Android の `searchDefaults` と同じ）
    const first = (c: Column) => {
      const same = mine.filter((o) => o.profile === c.profile);
      return (same.find((o) => onSearchPage(urlOf(o))) ?? same[0]) === c;
    };
    return { site, mine, picked: mine.filter((c) => choice[c.id] ?? first(c)).map((c) => c.id) };
  });
  const targets = sites.flatMap((s) => s.picked);
  const canSubmit = query.trim() !== "" && targets.length > 0;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.isComposing && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  const pick = (id: string, on: boolean) => setChoice((c) => ({ ...c, [id]: on }));
  const toggle = (mine: Column[], on: boolean) =>
    setChoice((c) => {
      const next = { ...c };
      for (const { id } of mine) {
        if (on) delete next[id];
        else next[id] = false;
      }
      return next;
    });

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); if (canSubmit) onSubmit(query.trim(), targets, choice); }}>
        <h2 id={titleId}>{tr("まとめて検索", "Search sites")}</h2>
        <input type="search" className="text-input" aria-label={tr("検索キーワード", "Search for")} value={query} autoFocus onChange={(e) => setQuery(e.target.value)} />
        <div className="radio-list">
          {sites.map(({ site, mine, picked }) => (
            <div key={site} className="search-site">
              <label className="radio-row">
                <input type="checkbox" checked={picked.length > 0} onChange={(e) => toggle(mine, e.target.checked)} />
                <SiteMark site={site} size={22} />
                <span>{siteName(site)}</span>
              </label>
              {picked.length > 0 && mine.length > 1 && (
                <div className="search-columns" role="group" aria-label={tr(`${siteName(site)} のカラム`, `${siteName(site)} column`)}>
                  {mine.map((c) => (
                    <label key={c.id}>
                      <input type="checkbox" checked={picked.includes(c.id)} onChange={(e) => pick(c.id, e.target.checked)} />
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
          <button type="button" className="secondary plain" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={!canSubmit}>{tr("検索", "Search")}</button>
        </div>
      </form>
    </div>
  );
}
