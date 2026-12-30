import { useEffect, useId, useRef, useState } from "react";
import type { Profile } from "../bindings/Profile";
import type { SharedProfile } from "../bindings/SharedProfile";
import type { SiteId } from "../bindings/SiteId";
import { freeName } from "../columnView";
import { getBackend } from "../ipc";
import { useOverlay } from "../state/useOverlay";
import { tr } from "../lang";
import { SITES, siteName } from "../theme";
import { SiteMark } from "./SiteMark";

const NEW = "__new__";

/** `address` は、URL を指定したカラム（`web`）だけが持つ */
export type AddColumnChoice = ({ site: Exclude<SiteId, "web"> } | { site: "web"; address: string }) & ({ profile: string } | { newProfileName: string } | { shared: SharedProfile });

type Props = {
  profiles: Profile[];
  /** スマホにあって、この PC にないプロファイル */
  phone: SharedProfile[];
  initialSite?: SiteId;
  onSubmit: (c: AddColumnChoice) => void;
  /** 入れた URL が対応サイトのものだった。そのサイトのカラムとして追加し直す */
  onSupported: (site: SiteId, url: string) => void;
  /** あれば、登録済みのカラムとプロファイルから選ぶ画面に切り替えられる */
  onReuse?: () => void;
  onClose: () => void;
};

/** 最初に選んでおくプロファイル。`web` は、別のサイトのログインに混ぜないように、新しいものにする */
const firstProfile = (profiles: Profile[], phone: SharedProfile[], site: SiteId): string => {
  if (site === "web") return NEW;
  const shared = phone.find((p) => p.site === site);
  return profiles.find((p) => p.site === site)?.id ?? (shared ? phoneKey(shared) : NEW);
};
const phoneKey = (p: SharedProfile): string => `phone:${p.name}`;

/** サイトとプロファイルを 1 画面で選ぶ。開いている間はサイトのページを隠す */
export function AddColumnDialog({ profiles, phone, initialSite = "x", onSubmit, onSupported, onReuse, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [site, setSite] = useState<SiteId>(initialSite);
  const mine = profiles.filter((p) => p.site === site);
  const shared = phone.filter((p) => p.site === site);
  const [picked, setPicked] = useState<string>(firstProfile(profiles, phone, initialSite));
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [badAddress, setBadAddress] = useState(false);
  const chosenShared = shared.find((p) => phoneKey(p) === picked);
  const choice = chosenShared || mine.some((p) => p.id === picked) ? picked : NEW;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  const pickSite = (s: SiteId) => {
    setSite(s);
    setPicked(firstProfile(profiles, phone, s));
  };
  const reading = useRef(false);
  const web = site === "web";
  const canSubmit = web ? address.trim() !== "" : choice !== NEW || name.trim() !== "";
  const submit = async () => {
    if (!canSubmit || reading.current) return;
    const profile = (fallback: string) => (choice === NEW ? { newProfileName: name.trim() || freeName(fallback, mine) } : { profile: choice });
    if (chosenShared && site !== "web") return onSubmit({ site, shared: chosenShared });
    if (!web) return onSubmit({ site, ...profile("") });
    reading.current = true;
    const read = await (await getBackend()).parseWebAddress(address).finally(() => (reading.current = false));
    if (read.type === "invalid") setBadAddress(true);
    else if (read.type === "supported") {
      pickSite(read.site);
      onSupported(read.site, read.url);
    }
    else onSubmit({ site, address: read.url, ...profile(read.host) });
  };

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); void submit(); }}>
        <h2 id={titleId}>{tr("カラムを追加", "Add column")}</h2>
        <fieldset>
          <legend>{tr("サイト", "Site")}</legend>
          <div className="site-grid">
            {SITES.map((s) => (
              <button key={s} type="button" className="site-card" aria-pressed={site === s} onClick={() => pickSite(s)} autoFocus={s === site}>
                <SiteMark site={s} size={28} />
                <span>{siteName(s)}</span>
              </button>
            ))}
          </div>
        </fieldset>
        {web && (
          <label className="field">
            <span>URL</span>
            <input type="text" inputMode="url" className="text-input" placeholder="https://" value={address} aria-invalid={badAddress} autoFocus onChange={(e) => { setAddress(e.target.value); setBadAddress(false); }} />
            {badAddress && <span className="field-error" role="alert">{tr("開けない URL です", "This URL can’t be opened")}</span>}
          </label>
        )}
        <fieldset>
          <legend>{tr("プロファイル（アカウント）", "Profile (account)")}</legend>
          <div className="radio-list">
            {mine.map((p) => (
              <label key={p.id} className="radio-row">
                <input type="radio" name="profile" checked={choice === p.id} onChange={() => setPicked(p.id)} />
                <span>{p.name}</span>
              </label>
            ))}
            {shared.map((p) => (
              <label key={phoneKey(p)} className="radio-row">
                <input type="radio" name="profile" checked={choice === phoneKey(p)} onChange={() => setPicked(phoneKey(p))} />
                <span>{p.name}</span>
                <span className="hint">{tr("スマホにあります", "On your phone")}</span>
              </label>
            ))}
            <label className="radio-row">
              <input type="radio" name="profile" checked={choice === NEW} onChange={() => setPicked(NEW)} />
              <span>{tr("新しいプロファイル", "New profile")}</span>
              <input type="text" className="text-input" aria-label={tr("新しいプロファイルの名前", "New profile name")} placeholder={web ? tr("名前（省略可）", "Name (optional)") : tr("名前（例：仕事用）", "Name (e.g. Work)")} value={name} onFocus={() => setPicked(NEW)} onChange={(e) => setName(e.target.value)} />
            </label>
          </div>
        </fieldset>
        <div className="dialog-actions">
          {onReuse && <><button type="button" className="secondary" onClick={onReuse}>{tr("登録済みから選ぶ", "Choose existing")}</button><span className="spacer" /></>}
          <button type="button" className="secondary" onClick={onClose}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={!canSubmit}>{tr("カラムを追加", "Add column")}</button>
        </div>
      </form>
    </div>
  );
}
