import { useEffect, useState } from "react";
import type { SharedProfile } from "../bindings/SharedProfile";
import type { SyncDevice } from "../bindings/SyncDevice";
import type { SyncState } from "../bindings/SyncState";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { syncRows, type SyncRow } from "../columnView";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import { IconPhone, IconWarn } from "./Icons";
import { ProfileMark } from "./SiteMark";

/** 「あとで見る」とプロファイルを、同じ Wi-Fi にいるスマホとそろえる */
export function SyncSection({ sync, workspace, onApply }: { sync: SyncState | null; workspace: Workspace; onApply: (cmd: WorkspaceCommand) => void }) {
  // 設定を閉じたら、出していたコードではつなげなくする
  useEffect(() => () => void getBackend().then((b) => b.showSyncQr(false)), []);
  const showQr = (show: boolean) => void getBackend().then((b) => b.showSyncQr(show));

  return (
    <section aria-labelledby="s-sync">
      <h2 id="s-sync"><IconPhone />{tr("スマホとの同期", "Sync with your phone")}</h2>
      <label className="check">
        <input type="checkbox" checked={sync?.on ?? false} disabled={sync === null} onChange={(e) => { const on = e.target.checked; void getBackend().then((b) => b.setSync(on)); }} />
        {tr("同じ Wi-Fi にいるスマホと同期する", "Sync with your phone on the same Wi-Fi")}
      </label>
      {sync?.error && <div className="refresh-warning" role="alert"><IconWarn size={14} /><span>{sync.error}</span></div>}
      {sync?.on && (
        <>
          <div className="hint">{tr("Windows のファイアウォールの確認が表示されたら、許可してください。", "If Windows Firewall asks, allow access.")}</div>
          {sync.devices.length > 0 && (
            <ul className="profile-list">
              {sync.devices.map((d) => <DeviceRow key={d.id} device={d} />)}
            </ul>
          )}
          {sync.devices.length > 0 && <SyncChoices workspace={workspace} phone={sync.profiles} onApply={onApply} />}
          {sync.qr ? (
            <div className="sync-qr">
              {/* 読み取れるように、ダークでも白地に黒 */}
              <svg viewBox={`-4 -4 ${sync.qr.size + 8} ${sync.qr.size + 8}`} role="img" aria-label={tr("スマホをつなぐ QR コード", "QR code to connect your phone")} shapeRendering="crispEdges">
                <rect x="-4" y="-4" width="100%" height="100%" fill="#fff" />
                <path d={sync.qr.path} fill="#000" />
              </svg>
              <div>
                <p>{tr("スマホの snacchi で設定を開き、「PC との同期」の「QR コードを読み取る」を押してください。", "In snacchi on your phone, go to Settings → Sync with your PC → Scan QR code.")}</p>
                <button type="button" className="secondary" onClick={() => showQr(false)}>{tr("閉じる", "Close")}</button>
              </div>
            </div>
          ) : (
            !sync.error && <div className="input-row"><button type="button" className="secondary" onClick={() => showQr(true)}>{tr("スマホをつなぐ", "Connect a phone")}</button></div>
          )}
        </>
      )}
    </section>
  );
}

/** 何を同期するか。スマホの設定の画面と共通で、どちらで変えてもよい */
function SyncChoices({ workspace, phone, onApply }: { workspace: Workspace; phone: SharedProfile[]; onApply: (cmd: WorkspaceCommand) => void }) {
  const { later, profiles } = workspace.sync;
  const rows = syncRows(workspace, phone);
  const set = (list: SyncRow[], on: boolean) => onApply({ type: "set_profile_sync", profiles: list.map(({ profile: { site, name } }) => ({ site, name })), on });
  return (
    <>
      <label className="check">
        <input type="checkbox" checked={later.on} onChange={(e) => onApply({ type: "set_sync_feature", feature: "later", on: e.target.checked })} />
        {tr("あとで見る", "Saved posts")}
      </label>
      <label className="check">
        <input type="checkbox" checked={profiles.on} onChange={(e) => onApply({ type: "set_sync_feature", feature: "profiles", on: e.target.checked })} />
        {tr("プロファイル", "Profiles")}
      </label>
      {profiles.on && (
        <div className="sync-profiles">
          <div className="hint">{tr("オンにしたプロファイルは PC とスマホの両方に追加され、名前、アイコン、削除も同期されます。ログインは、それぞれで必要です。", "Profiles you turn on are added on both your PC and phone, and their names, icons, and deletion are synced. You log in on each device.")}</div>
          {rows.length > 1 && (
            <div className="input-row">
              <button type="button" className="secondary" disabled={rows.every((r) => r.on)} onClick={() => set(rows, true)}>{tr("全部オン", "Turn all on")}</button>
              <button type="button" className="secondary" disabled={!rows.some((r) => r.on)} onClick={() => set(rows, false)}>{tr("全部オフ", "Turn all off")}</button>
            </div>
          )}
          {rows.map((r) => (
            <label key={`${r.profile.site}:${r.profile.name}`} className="check">
              <input type="checkbox" checked={r.on} onChange={(e) => set([r], e.target.checked)} />
              <ProfileMark profile={r.profile} size={22} />
              <span className="sync-profile-name">{r.profile.name}</span>
              {r.onlyOnPhone && <span className="hint">{tr("スマホにあります", "On your phone")}</span>}
            </label>
          ))}
        </div>
      )}
    </>
  );
}

function DeviceRow({ device }: { device: SyncDevice }) {
  const [confirming, setConfirming] = useState(false);
  const date = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "medium", timeStyle: "short" });
  const remove = () => void getBackend().then((b) => b.removeSyncDevice(device.id));
  return (
    <li className="profile-row sync-device">
      <span className="profile-name">{device.name}</span>
      <span className="hint">{device.last_sync === null ? tr("まだ同期していません", "Not synced yet") : tr("最後の同期：", "Last synced: ") + date.format(device.last_sync * 1000)}</span>
      {confirming ? (
        <>
          <button type="button" className="danger" onClick={remove}>{tr("このスマホとの同期をやめる", "Stop syncing")}</button>
          <button type="button" className="secondary plain" onClick={() => setConfirming(false)}>{tr("キャンセル", "Cancel")}</button>
        </>
      ) : (
        <button type="button" className="danger" onClick={() => setConfirming(true)}>{tr("削除", "Remove")}</button>
      )}
      {device.version_gap && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{device.version_gap}</span></div>}
    </li>
  );
}
