import { useEffect, useId, useState } from "react";
import type { Profile } from "../bindings/Profile";
import type { SiteId } from "../bindings/SiteId";
import { useOverlay } from "../state/useOverlay";
import { SITE_NAME } from "../theme";
import { SiteMark } from "./SiteMark";

const SITES: SiteId[] = ["x", "pommu", "chiact"];
const NEW = "__new__";

export type AddColumnChoice = { site: SiteId; profile: string } | { site: SiteId; newProfileName: string };

type Props = { profiles: Profile[]; initialSite?: SiteId; onSubmit: (c: AddColumnChoice) => void; onClose: () => void };

/** サイトとプロファイルを 1 画面で選ぶ。開いている間はサイトのページを隠す */
export function AddColumnDialog({ profiles, initialSite = "x", onSubmit, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [site, setSite] = useState<SiteId>(initialSite);
  const mine = profiles.filter((p) => p.site === site);
  const [picked, setPicked] = useState<string>(mine[0]?.id ?? NEW);
  const [name, setName] = useState("");
  const choice = mine.some((p) => p.id === picked) ? picked : NEW;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  const pickSite = (s: SiteId) => {
    setSite(s);
    setPicked(profiles.find((p) => p.site === s)?.id ?? NEW);
  };
  const canSubmit = choice !== NEW || name.trim() !== "";
  const submit = () => {
    if (!canSubmit) return;
    onSubmit(choice === NEW ? { site, newProfileName: name.trim() } : { site, profile: choice });
  };

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); submit(); }}>
        <h2 id={titleId}>カラムを追加</h2>
        <fieldset>
          <legend>サイト</legend>
          <div className="site-grid">
            {SITES.map((s) => (
              <button key={s} type="button" className="site-card" aria-pressed={site === s} onClick={() => pickSite(s)} autoFocus={s === site}>
                <SiteMark site={s} size={28} />
                <span>{SITE_NAME[s]}</span>
              </button>
            ))}
          </div>
        </fieldset>
        <fieldset>
          <legend>プロファイル（アカウント）</legend>
          <p className="hint">ログイン情報はプロファイルごとに分かれます。同じサイトの別アカウントは別のプロファイルで開きます。</p>
          <div className="radio-list">
            {mine.map((p) => (
              <label key={p.id} className="radio-row">
                <input type="radio" name="profile" checked={choice === p.id} onChange={() => setPicked(p.id)} />
                <span>{p.name}</span>
              </label>
            ))}
            <label className="radio-row">
              <input type="radio" name="profile" checked={choice === NEW} onChange={() => setPicked(NEW)} />
              <span>新しいプロファイル</span>
              <input type="text" className="text-input" aria-label="新しいプロファイルの名前" placeholder="名前（例：仕事用）" value={name} onFocus={() => setPicked(NEW)} onChange={(e) => setName(e.target.value)} />
            </label>
          </div>
        </fieldset>
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={onClose}>キャンセル</button>
          <button type="submit" className="primary" disabled={!canSubmit}>カラムを追加</button>
        </div>
      </form>
    </div>
  );
}
