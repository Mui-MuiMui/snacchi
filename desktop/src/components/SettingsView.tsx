import { Fragment, useEffect, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnId } from "../bindings/ColumnId";
import type { Profile } from "../bindings/Profile";
import type { QuietHours } from "../bindings/QuietHours";
import type { Settings } from "../bindings/Settings";
import type { Theme } from "../bindings/Theme";
import type { UpdateState } from "../bindings/UpdateState";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { getBackend } from "../ipc";
import { canNotify, clampColumnWidth, COLUMN_WIDTH_DEFAULT, notifyLabel, profileMono, refreshesXOften, X_REFRESH_WARNING } from "../columnView";
import { IconWarn } from "./Icons";
import { useOverlay } from "../state/useOverlay";
import { SITE_NAME } from "../theme";
import { SetsSection } from "./SetsSection";
import { ShortcutsSection } from "./ShortcutsSection";
import { SiteMark } from "./SiteMark";

type Props = {
  workspace: Workspace;
  update: UpdateState;
  onApply: (cmd: WorkspaceCommand) => void;
  onUpdate: () => void;
  onImport: () => void;
  onClose: () => void;
};

const VARS = ["{site}", "{account}", "{postId}", "{mediaId}", "{n}", "{date}"];
const SAMPLE: Record<string, string> = { "{site}": "x", "{account}": "hobby_acct", "{postId}": "1790001", "{mediaId}": "F9xQ2aBc", "{n}": "1", "{date}": "20261220" };
const SUSPEND = [60, 180, 300, 600, 900];
const DISCARD = [600, 1800, 3600, 7200];
const REFRESH: Array<[number | null, string]> = [[null, "しない"], [60, "1 分ごと"], [300, "5 分ごと"], [900, "15 分ごと"]];
const THEMES: Array<[Theme, string]> = [["light", "ライト"], ["dark", "ダーク"], ["system", "OS に合わせる"]];

const fileExample = (tpl: string) => Object.entries(SAMPLE).reduce((s, [k, v]) => s.replaceAll(k, v), tpl).replaceAll("/", "\\") + ".jpg";
const minutes = (secs: number) => (secs >= 3600 && secs % 3600 === 0 ? `${secs / 3600} 時間` : secs % 60 === 0 ? `${secs / 60} 分` : `${secs} 秒`);

/** 設定。カラムの場所に全面で出すので、サイトのページは隠す */
export function SettingsView({ workspace, update: appUpdate, onApply, onUpdate, onImport, onClose }: Props) {
  useOverlay(true);
  const s = workspace.settings;
  const update = (patch: Partial<Settings>) => onApply({ type: "update_settings", settings: { ...s, ...patch } });
  const [template, setTemplate] = useState(s.filename_template);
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
    <main className="settings" aria-label="設定">
      <div className="settings-head">
        <h1>設定</h1>
        {appUpdate.type === "downloading" ? (
          <span className="hint">更新中 {appUpdate.percent}%</span>
        ) : (
          appUpdate.type !== "none" && <button type="button" className="primary" onClick={onUpdate}>アプリを {appUpdate.version} に更新</button>
        )}
        <span className="spacer" />
        <button type="button" className="secondary" onClick={onClose}>閉じる</button>
      </div>
      <div className="settings-grid">
        <div className="settings-col">
          <section aria-labelledby="s-save">
            <h2 id="s-save">保存</h2>
            <label className="field">
              <span>保存先フォルダ</span>
              <span className="input-row">
                <input className="text-input mono" value={root} onChange={(e) => setRoot(e.target.value)} onBlur={() => root !== s.save_root && update({ save_root: root })} />
                <button type="button" className="secondary" onClick={() => void pick()}>選択</button>
              </span>
            </label>
            <label className="field">
              <span>ファイル名</span>
              <input className="text-input mono" value={template} onChange={(e) => setTemplate(e.target.value)} onBlur={() => template !== s.filename_template && update({ filename_template: template })} />
            </label>
            <div className="chips">
              {VARS.map((v) => (
                <button key={v} type="button" className="chip-button" onClick={() => { const t = template + v; setTemplate(t); update({ filename_template: t }); }}>{v}</button>
              ))}
            </div>
            <div className="example">例：{fileExample(template)}</div>
          </section>
          <StartAndCloseSection settings={s} onChange={update} />
          <section aria-labelledby="s-mem">
            <h2 id="s-mem">メモリ</h2>
            <Select label="見ていないカラムを休止するまで" value={s.suspend_after_secs} options={SUSPEND} onChange={(v) => update({ suspend_after_secs: v })} />
            <Select label="休止したカラムを閉じる（破棄する）まで" value={s.discard_after_secs} options={DISCARD} onChange={(v) => update({ discard_after_secs: v })} />
          </section>
          <section aria-labelledby="s-look">
            <h2 id="s-look">外観</h2>
            <div className="segmented" role="radiogroup" aria-label="外観">
              {THEMES.map(([t, label]) => (
                <button key={t} type="button" role="radio" aria-checked={s.theme === t} onClick={() => update({ theme: t })}>{label}</button>
              ))}
            </div>
          </section>
          <ShortcutsSection />
          <section aria-labelledby="s-file">
            <h2 id="s-file">カラムと設定のファイル</h2>
            <div className="input-row">
              <button type="button" className="secondary" onClick={() => void getBackend().then((b) => b.exportSettings())}>書き出す</button>
              <button type="button" className="secondary" onClick={onImport}>読み込む</button>
            </div>
          </section>
        </div>
        <div className="settings-col">
          <SetsSection workspace={workspace} onApply={onApply} />
          <section aria-labelledby="s-prof">
            <h2 id="s-prof">プロファイル</h2>
            <ul className="profile-list">
              {workspace.profiles.map((p) => (
                <ProfileRow key={p.id} profile={p} columns={workspace.columns.filter((c) => c.profile === p.id).length} onApply={onApply} />
              ))}
            </ul>
            <div className="hint">削除すると、そのプロファイルのログイン情報が消え、使っているカラムも閉じます。</div>
          </section>
          {workspace.columns.length > 0 && (
            <section aria-labelledby="s-width">
              <h2 id="s-width">カラムの幅</h2>
              <ul className="setting-columns">
                <BySet workspace={workspace}>
                  {(c, name) => <WidthInput label={`${name} の幅`} value={c.width_px} onCommit={(px) => setWidth(c.id, px)} />}
                </BySet>
              </ul>
              <form className="all-width" noValidate onSubmit={(e) => { e.preventDefault(); workspace.columns.forEach((c) => setWidth(c.id, allWidth)); }}>
                <WidthInput label="すべてのカラムの幅" value={allWidth} onCommit={setAllWidth} />
                <button type="submit" className="secondary">すべてこの幅にする</button>
              </form>
            </section>
          )}
          <section aria-labelledby="s-auto">
            <h2 id="s-auto">自動更新と通知</h2>
            <QuietHoursRow hours={s.quiet_hours} onChange={(quiet_hours) => update({ quiet_hours })} />
            {workspace.columns.some((c) => refreshesXOften(c, workspace.columns)) && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{X_REFRESH_WARNING}</span></div>}
            {workspace.columns.length === 0 && <div className="hint">カラムがありません</div>}
            <ul className="setting-columns">
              <BySet workspace={workspace}>
                {(c, name) => (
                  <>
                    <select aria-label={`${name} の自動更新`} value={String(c.auto_refresh_secs)} onChange={(e) => onApply({ type: "set_auto_refresh", id: c.id, every_secs: e.target.value === "null" ? null : Number(e.target.value) })}>
                      {REFRESH.map(([v, l]) => <option key={l} value={String(v)}>{l}</option>)}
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

function StartAndCloseSection({ settings, onChange }: { settings: Settings; onChange: (patch: Partial<Settings>) => void }) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => void getBackend().then((b) => b.getAutostart()).then(setAutostart), []);
  return (
    <section aria-labelledby="s-start">
      <h2 id="s-start">起動と終了</h2>
      <label className="check"><input type="checkbox" checked={autostart ?? false} disabled={autostart === null} onChange={(e) => { const on = e.target.checked; void getBackend().then((b) => b.setAutostart(on)).then(setAutostart); }} />PC の起動時に開く</label>
      <label className="check"><input type="checkbox" checked={settings.close_to_tray} onChange={(e) => onChange({ close_to_tray: e.target.checked })} />ウィンドウを閉じてもタスクトレイに残す</label>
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
              <span className="setting-column-name"><SiteMark site={c.site} home={c.home} size={18} />{name}</span>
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
      <label className="check"><input type="checkbox" checked={hours.on} onChange={(e) => onChange({ ...hours, on: e.target.checked })} />通知を止める時間帯</label>
      {hours.on && (
        <span className="time-range">
          <TimeInput label="開始" mins={hours.start_mins} onCommit={(start_mins) => onChange({ ...hours, start_mins })} />
          〜
          <TimeInput label="終了" mins={hours.end_mins} onCommit={(end_mins) => onChange({ ...hours, end_mins })} />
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

function ProfileRow({ profile, columns, onApply }: { profile: Profile; columns: number; onApply: (c: WorkspaceCommand) => void }) {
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
    <li className="profile-row">
      <span className="profile-mono" aria-hidden="true">{profileMono(profile.name)}</span>
      {editing ? (
        <input className="text-input" autoFocus aria-label="プロファイル名" value={name} onChange={(e) => setName(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
      ) : (
        <span className="profile-name">{profile.name}</span>
      )}
      <span className="hint">{SITE_NAME[profile.site]} · {columns} カラム</span>
      {confirming ? (
        <>
          <button type="button" className="danger" onClick={() => onApply({ type: "delete_profile", id: profile.id })}>ログイン情報ごと削除</button>
          <button type="button" className="secondary" onClick={() => setConfirming(false)}>キャンセル</button>
        </>
      ) : (
        <>
          <button type="button" className="secondary" onClick={() => setEditing(true)}>名前を変更</button>
          <button type="button" className="secondary" onClick={() => setConfirming(true)}>削除</button>
        </>
      )}
    </li>
  );
}
