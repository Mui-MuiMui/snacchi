import { Fragment, useEffect, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import type { QuietHours } from "../bindings/QuietHours";
import type { SetId } from "../bindings/SetId";
import type { SharedProfile } from "../bindings/SharedProfile";
import type { Settings } from "../bindings/Settings";
import type { Theme } from "../bindings/Theme";
import type { UpdateState } from "../bindings/UpdateState";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { getBackend } from "../ipc";
import type { Language } from "../bindings/Language";
import { canNotify, clampColumnWidth, COLUMN_WIDTH_DEFAULT, columnCount, isSynced, notifyLabel, refreshesOften, refreshOptions, refreshWarning, sharedProfile } from "../columnView";
import { plural, tr } from "../lang";
import { IconBell, IconClock, IconCopy, IconGlobe, IconImage, IconPerson, IconPower, IconSave, IconSwap, IconWarn } from "./Icons";
import { useOverlay } from "../state/useOverlay";
import { useSync } from "../state/useSync";
import { siteName } from "../theme";
import { SetsSection } from "./SetsSection";
import { ShortcutsSection } from "./ShortcutsSection";
import { ColumnMark, ProfileMark } from "./SiteMark";
import { SyncSection } from "./SyncSection";

type Props = {
  workspace: Workspace;
  statuses: Record<string, ColumnStatus>;
  update: UpdateState;
  onApply: (cmd: WorkspaceCommand) => void;
  onUpdate: () => void;
  onImport: () => void;
  /** セットにカラムを足す */
  onAddTo: (set: SetId) => void;
  onClose: () => void;
};

const VARS = ["{site}", "{account}", "{postId}", "{mediaId}", "{n}", "{date}"];
const SAMPLE: Record<string, string> = { "{site}": "x", "{account}": "hobby_acct", "{postId}": "1790001", "{mediaId}": "F9xQ2aBc", "{n}": "1", "{date}": "20261220" };
const SUSPEND = [60, 180, 300, 600, 900];
const DISCARD = [600, 1800, 3600, 7200];
const themes = (): Array<[Theme, string]> => [["light", tr("ライト", "Light")], ["dark", tr("ダーク", "Dark")], ["system", tr("OS に合わせる", "System")]];
/** 読めない言語になっていても選び直せるように、言語の名前は訳さない */
const languages = (): Array<[Language, string]> => [["system", tr("OS に合わせる", "System")], ["ja", "日本語"], ["en", "English"]];

/** 投稿の中の画像が、それぞれ違う名前になる形式か。決まりは `filename.rs` の `validate_template` と同じ */
const namesEachImage = (tpl: string) => tpl.includes("{mediaId}") || (tpl.includes("{postId}") && tpl.includes("{n}"));
const fileExample = (tpl: string) => Object.entries(SAMPLE).reduce((s, [k, v]) => s.replaceAll(k, v), tpl).replaceAll("/", "\\") + ".jpg";
const minutes = (secs: number) => (secs >= 3600 && secs % 3600 === 0 ? tr(`${secs / 3600} 時間`, plural(secs / 3600, "hour")) : secs % 60 === 0 ? tr(`${secs / 60} 分`, `${secs / 60} min`) : tr(`${secs} 秒`, `${secs} sec`));

/** 設定。カラムの場所に全面で出すので、サイトのページは隠す */
export function SettingsView({ workspace, statuses, update: appUpdate, onApply, onUpdate, onImport, onAddTo, onClose }: Props) {
  useOverlay(true);
  const s = workspace.settings;
  const update = (patch: Partial<Settings>) => onApply({ type: "update_settings", settings: { ...s, ...patch } });
  const [template, setTemplate] = useState(s.filename_template);
  const sync = useSync();
  // オフの間や、つないでいない間の削除は、スマホに伝わらない
  const syncing = sync !== null && sync.on && sync.devices.length > 0;
  const [root, setRoot] = useState(s.save_root);
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => void getBackend().then((b) => b.getVersion()).then(setVersion), []);
  const [allWidth, setAllWidth] = useState(COLUMN_WIDTH_DEFAULT);
  const setWidth = (id: ColumnId, width_px: number) => onApply({ type: "set_column_width", id, width_px });
  const pick = async () => {
    const dir = await (await getBackend()).pickFolder();
    if (dir === null) return;
    setRoot(dir);
    if (dir !== s.save_root) update({ save_root: dir });
  };

  return (
    <main className="settings" aria-label={tr("設定", "Settings")}>
      <div className="settings-head">
        <h1>{tr("設定", "Settings")}</h1>
        {appUpdate.type === "downloading" ? (
          <span className="hint">{tr(`更新中 ${appUpdate.percent}%`, `Updating ${appUpdate.percent}%`)}</span>
        ) : (
          appUpdate.type === "none" ? <UpdateCheck /> : <button type="button" className="primary" onClick={onUpdate}>{tr(`アプリを ${appUpdate.version} に更新`, `Update to ${appUpdate.version}`)}</button>
        )}
        <span className="spacer" />
        <button type="button" className="secondary" onClick={onClose}>{tr("閉じる", "Close")}</button>
      </div>
      <div className="settings-grid">
        <div className="settings-col">
          <section aria-labelledby="s-save">
            <h2 id="s-save"><IconSave />{tr("保存", "Saving")}</h2>
            <label className="field">
              <span>{tr("保存先フォルダ", "Save to")}</span>
              <span className="input-row">
                <input className="text-input mono" value={root} onChange={(e) => setRoot(e.target.value)} onBlur={() => root !== s.save_root && update({ save_root: root })} />
                <button type="button" className="secondary" onClick={() => void pick()}>{tr("選択", "Browse")}</button>
              </span>
            </label>
            <label className="field">
              <span>{tr("ファイル名", "File name")}</span>
              <input className="text-input mono" value={template} onChange={(e) => setTemplate(e.target.value)} onBlur={() => template !== s.filename_template && update({ filename_template: template })} />
            </label>
            <div className="chips">
              {VARS.map((v) => (
                <button key={v} type="button" className="chip-button" onClick={() => { const t = template + v; setTemplate(t); if (namesEachImage(t)) update({ filename_template: t }); }}>{v}</button>
              ))}
            </div>
            <div className="example">{namesEachImage(template) ? tr("例：", "Example: ") + fileExample(template) : tr("画像ごとに違う名前になるように、{mediaId} か、{postId} と {n} の両方を入れてください", "Add {mediaId}, or both {postId} and {n}, so that each image gets its own name")}</div>
          </section>
          <StartAndCloseSection settings={s} onChange={update} />
          <section aria-labelledby="s-mem">
            <h2 id="s-mem"><IconClock size={16} />{tr("メモリ", "Memory")}</h2>
            <Select label={tr("見ていないカラムを休止するまで", "Pause columns not in view after")} value={s.suspend_after_secs} options={SUSPEND} onChange={(v) => update({ suspend_after_secs: v })} />
            <Select label={tr("休止したカラムを閉じる（破棄する）まで", "Unload paused columns after")} value={s.discard_after_secs} options={DISCARD} onChange={(v) => update({ discard_after_secs: v })} />
          </section>
          <section aria-labelledby="s-look">
            <h2 id="s-look"><IconImage />{tr("外観", "Appearance")}</h2>
            <Segmented label={tr("外観", "Appearance")} options={themes()} value={s.theme} onChange={(theme) => update({ theme })} />
          </section>
          <section aria-labelledby="s-lang">
            <h2 id="s-lang"><IconGlobe />{tr("言語", "Language")}</h2>
            <Segmented label={tr("言語", "Language")} options={languages()} value={s.language} onChange={(language) => update({ language })} />
          </section>
          <SyncSection sync={sync} workspace={workspace} onApply={onApply} />
          <ShortcutsSection />
          <section aria-labelledby="s-file">
            <h2 id="s-file"><IconCopy />{tr("カラムと設定のファイル", "Columns and settings file")}</h2>
            <div className="input-row">
              <button type="button" className="secondary" onClick={() => void getBackend().then((b) => b.exportSettings())}>{tr("書き出す", "Export")}</button>
              <button type="button" className="secondary" onClick={onImport}>{tr("読み込む", "Import")}</button>
            </div>
          </section>
        </div>
        <div className="settings-col">
          <SetsSection workspace={workspace} statuses={statuses} onApply={onApply} onAddTo={onAddTo} />
          <section aria-labelledby="s-prof">
            <h2 id="s-prof"><IconPerson />{tr("プロファイル", "Profiles")}</h2>
            <ul className="profile-list">
              {workspace.profiles.map((p) => (
                <ProfileRow key={p.id} profile={p} shared={sharedProfile(workspace, p)} synced={syncing && isSynced(workspace, p)} columns={workspace.columns.filter((c) => c.profile === p.id).length} onApply={onApply} />
              ))}
            </ul>
            <div className="hint">{tr("削除すると、そのプロファイルのログイン情報が消え、使っているカラムも閉じます。", "Deleting a profile logs it out and closes its columns.")}</div>
          </section>
          {workspace.columns.length > 0 && (
            <section aria-labelledby="s-width">
              <h2 id="s-width"><IconSwap />{tr("カラムの幅", "Column width")}</h2>
              <ul className="setting-columns">
                <BySet workspace={workspace}>
                  {(c, name) => <WidthInput label={tr(`${name} の幅`, `${name} width`)} value={c.width_px} onCommit={(px) => setWidth(c.id, px)} />}
                </BySet>
              </ul>
              <form className="all-width" noValidate onSubmit={(e) => { e.preventDefault(); workspace.columns.forEach((c) => setWidth(c.id, allWidth)); }}>
                <WidthInput label={tr("すべてのカラムの幅", "Width for all columns")} value={allWidth} onCommit={setAllWidth} />
                <button type="submit" className="secondary">{tr("すべてこの幅にする", "Apply to all")}</button>
              </form>
            </section>
          )}
          <section aria-labelledby="s-auto">
            <h2 id="s-auto"><IconBell />{tr("自動更新と通知", "Auto-refresh and notifications")}</h2>
            <QuietHoursRow hours={s.quiet_hours} onChange={(quiet_hours) => update({ quiet_hours })} />
            {workspace.columns.some((c) => refreshesOften(c, workspace.columns)) && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{refreshWarning()}</span></div>}
            {workspace.columns.length === 0 && <div className="hint">{tr("カラムがありません", "No columns")}</div>}
            <ul className="setting-columns">
              <BySet workspace={workspace}>
                {(c, name) => (
                  <>
                    <select aria-label={tr(`${name} の自動更新`, `${name} auto-refresh`)} value={String(c.auto_refresh_secs)} onChange={(e) => onApply({ type: "set_auto_refresh", id: c.id, every_secs: e.target.value === "null" ? null : Number(e.target.value) })}>
                      {refreshOptions().map(([v, l]) => <option key={l} value={String(v)}>{l}</option>)}
                    </select>
                    {notifyLabel(c.site) && <label className="check"><input type="checkbox" checked={c.notify && canNotify(c)} disabled={!canNotify(c)} onChange={(e) => onApply({ type: "set_notify", id: c.id, on: e.target.checked })} />{notifyLabel(c.site)}</label>}
                  </>
                )}
              </BySet>
            </ul>
          </section>
        </div>
      </div>
      {version !== null && <div className="hint">snacchi {version}</div>}
    </main>
  );
}

/** すぐに新しいバージョンを確認する。見つかると `update` が届き、ここは更新のボタンに替わる */
function UpdateCheck() {
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState("");
  const check = async () => {
    setChecking(true);
    setResult("");
    try {
      if (!(await (await getBackend()).checkUpdate())) setResult(tr("最新のバージョンです", "You’re up to date"));
    } catch (e) {
      setResult(tr(`確認できませんでした：${e}`, `Couldn’t check for updates: ${e}`));
    }
    setChecking(false);
  };
  return (
    <>
      <button type="button" className="secondary" disabled={checking} onClick={() => void check()}>{checking ? tr("確認中…", "Checking…") : tr("更新を確認", "Check for updates")}</button>
      <span className="hint" role="status">{result}</span>
    </>
  );
}

function Segmented<T extends string>({ label, options, value, onChange }: { label: string; options: Array<[T, string]>; value: T; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {options.map(([v, text]) => (
        <button key={v} type="button" role="radio" aria-checked={value === v} onClick={() => onChange(v)}>{text}</button>
      ))}
    </div>
  );
}

function StartAndCloseSection({ settings, onChange }: { settings: Settings; onChange: (patch: Partial<Settings>) => void }) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => void getBackend().then((b) => b.getAutostart()).then(setAutostart), []);
  return (
    <section aria-labelledby="s-start">
      <h2 id="s-start"><IconPower />{tr("起動と終了", "Startup and closing")}</h2>
      <label className="check"><input type="checkbox" checked={autostart ?? false} disabled={autostart === null} onChange={(e) => { const on = e.target.checked; void getBackend().then((b) => b.setAutostart(on)).then(setAutostart); }} />{tr("PC の起動時に開く", "Open when the PC starts")}</label>
      <label className="check"><input type="checkbox" checked={settings.close_to_tray} onChange={(e) => onChange({ close_to_tray: e.target.checked })} />{tr("ウィンドウを閉じてもタスクトレイに残す", "Keep running in the system tray when closed")}</label>
    </section>
  );
}

/** カラムごとの設定の行。セットが複数あれば、セットの名前で区切る */
function BySet({ workspace, children }: { workspace: Workspace; children: (c: Column, name: string) => React.ReactNode }) {
  return workspace.sets.map((s) => {
    const mine = workspace.columns.filter((c) => c.set === s.id);
    return (
      <Fragment key={s.id}>
        {workspace.sets.length > 1 && mine.length > 0 && <li className="setting-set">{s.name}</li>}
        {mine.map((c) => {
          const name = workspace.profiles.find((p) => p.id === c.profile)?.name ?? "";
          return (
            <li key={c.id}>
              <span className="setting-column-name"><ColumnMark column={c} size={18} />{name}</span>
              {children(c, name)}
            </li>
          );
        })}
      </Fragment>
    );
  });
}

function QuietHoursRow({ hours, onChange }: { hours: QuietHours; onChange: (h: QuietHours) => void }) {
  return (
    <div className="quiet-hours">
      <label className="check"><input type="checkbox" checked={hours.on} onChange={(e) => onChange({ ...hours, on: e.target.checked })} />{tr("通知を止める時間帯", "Quiet hours")}</label>
      {hours.on && (
        <span className="time-range">
          <TimeInput label={tr("開始", "Start")} mins={hours.start_mins} onCommit={(start_mins) => onChange({ ...hours, start_mins })} />
          {tr("〜", "–")}
          <TimeInput label={tr("終了", "End")} mins={hours.end_mins} onCommit={(end_mins) => onChange({ ...hours, end_mins })} />
        </span>
      )}
    </div>
  );
}

/** 打っている途中の時刻は使わず、欄を離れたときに確定する */
function TimeInput({ label, mins, onCommit }: { label: string; mins: number; onCommit: (mins: number) => void }) {
  const two = (n: number) => String(n).padStart(2, "0");
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    setDraft(null);
    const [h, m] = (draft ?? "").split(":").map(Number);
    if (h !== undefined && m !== undefined && h * 60 + m !== mins) onCommit(h * 60 + m);
  };
  return <input className="text-input" type="time" aria-label={label} value={draft ?? `${two(Math.floor(mins / 60))}:${two(mins % 60)}`} onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />;
}

/** 打っている途中の値は範囲に丸めず、確定（Enter か、欄を離れたとき）で丸める */
function WidthInput({ label, value, onCommit }: { label: string; value: number; onCommit: (px: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    setDraft(null);
    if (!draft) return;
    const px = clampColumnWidth(Number(draft));
    if (px !== value) onCommit(px);
  };
  return (
    <span className="width-input">
      <input className="text-input" type="number" aria-label={label} value={draft ?? value} onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
      px
    </span>
  );
}

function Select({ label, value, options, onChange }: { label: string; value: number; options: number[]; onChange: (v: number) => void }) {
  const list = options.includes(value) ? options : [...options, value].sort((a, b) => a - b);
  return (
    <label className="field row">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(Number(e.target.value))}>
        {list.map((v) => <option key={v} value={v}>{minutes(v)}</option>)}
      </select>
    </label>
  );
}

function ProfileRow({ profile, shared, synced, columns, onApply }: { profile: Profile; shared: SharedProfile; synced: boolean; columns: number; onApply: (c: WorkspaceCommand) => void }) {
  const [editing, setEditing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [name, setName] = useState(profile.name);
  const commit = () => {
    setEditing(false);
    const n = name.trim();
    if (n && n !== profile.name) onApply({ type: "rename_profile", id: profile.id, name: n });
    else setName(profile.name);
  };
  return (
    <li className="profile-row wraps">
      <ProfileMark profile={shared} size={22} />
      {editing ? (
        <input className="text-input" autoFocus aria-label={tr("プロファイル名", "Profile name")} value={name} onChange={(e) => setName(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
      ) : (
        <span className="profile-name">{profile.name}</span>
      )}
      <span className="hint">{siteName(profile.site)} · {columnCount(columns)}</span>
      {confirming ? (
        <>
          <button type="button" className="danger" onClick={() => onApply({ type: "delete_profile", id: profile.id })}>{tr("ログイン情報ごと削除", "Delete and log out")}</button>
          <button type="button" className="secondary plain" onClick={() => setConfirming(false)}>{tr("キャンセル", "Cancel")}</button>
        </>
      ) : (
        <>
          <button type="button" className="secondary" onClick={() => setEditing(true)}>{tr("名前を変更", "Rename")}</button>
          <button type="button" className="danger" onClick={() => setConfirming(true)}>{tr("削除", "Delete")}</button>
        </>
      )}
      {confirming && synced && <div className="refresh-warning" role="alert"><IconWarn size={14} /><span>{tr("同期しているので、スマホからも削除され、スマホでのログイン情報も消えます。", "It’s synced, so it’s also deleted from your phone and logged out there.")}</span></div>}
    </li>
  );
}
