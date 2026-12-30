import { useEffect, useState } from "react";
import type { SyncDevice } from "../bindings/SyncDevice";
import type { SyncState } from "../bindings/SyncState";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import { IconWarn } from "./Icons";

/** 「あとで見る」と、プロファイルの名前とアイコンを、同じ Wi-Fi にいるスマホとそろえる */
export function SyncSection() {
  const [sync, setSync] = useState<SyncState | null>(null);
  useEffect(() => {
    let disposed = false;
    let unlisten = () => {};
    void (async () => {
      const b = await getBackend();
      unlisten = await b.listen("sync", setSync);
      if (disposed) return unlisten();
      setSync(await b.getSync());
    })();
    return () => {
      disposed = true;
      unlisten();
      // 設定を閉じたら、出していたコードではつなげなくする
      void getBackend().then((b) => b.showSyncQr(false));
    };
  }, []);
  const showQr = (show: boolean) => void getBackend().then((b) => b.showSyncQr(show));

  return (
    <section aria-labelledby="s-sync">
      <h2 id="s-sync">{tr("スマホとの同期", "Sync with your phone")}</h2>
      <label className="check">
        <input type="checkbox" checked={sync?.on ?? false} disabled={sync === null} onChange={(e) => { const on = e.target.checked; void getBackend().then((b) => b.setSync(on)); }} />
        {tr("同じ Wi-Fi にいるスマホと同期する", "Sync with your phone on the same Wi-Fi")}
      </label>
      {sync?.error && <div className="refresh-warning" role="alert"><IconWarn size={14} /><span>{sync.error}</span></div>}
      {sync?.on && (
        <>
          <div className="hint">{tr("「あとで見る」と、プロファイルの名前とアイコンが同じになります。ログインは、PC とスマホのそれぞれで必要です。", "Keeps your saved posts and the names and icons of your profiles the same. You still log in on each device.")}</div>
          <div className="hint">{tr("Windows のファイアウォールの確認が表示されたら、許可してください。", "If Windows Firewall asks, allow access.")}</div>
          {sync.devices.length > 0 && (
            <ul className="profile-list">
              {sync.devices.map((d) => <DeviceRow key={d.id} device={d} />)}
            </ul>
          )}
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
          <button type="button" className="secondary" onClick={() => setConfirming(false)}>{tr("キャンセル", "Cancel")}</button>
        </>
      ) : (
        <button type="button" className="secondary" onClick={() => setConfirming(true)}>{tr("削除", "Remove")}</button>
      )}
      {device.version_gap && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{device.version_gap}</span></div>}
    </li>
  );
}
