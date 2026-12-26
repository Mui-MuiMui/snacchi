import { useEffect, useRef, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Notice } from "../bindings/Notice";
import type { DownloadProgress } from "../bindings/DownloadProgress";
import type { NavigateAction } from "../bindings/NavigateAction";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { canNotify, columnKind, countLabel, displayUrl, notifyLabel, refreshLabel, startPageHint, X_REFRESH_WARNING, type ColumnKind } from "../columnView";
import { IconBack, IconBox, IconCheck, IconClock, IconClose, IconForward, IconMore, IconReload, IconWarn } from "./Icons";
import { SiteMark } from "./SiteMark";

type Props = {
  column: Column;
  profileName: string;
  /** 選択中（キーボード操作の対象） */
  active?: boolean;
  onActivate?: () => void;
  /** このカラムを移動・コピーできるセット */
  otherSets?: ColumnSet[];
  /** X のカラムをたくさん更新している（注意を出す） */
  refreshesOften?: boolean;
  status: ColumnStatus | undefined;
  notice?: Notice;
  onCloseNotice?: () => void;
  progress?: DownloadProgress;
  /** 失敗の表示を見せるとき（開発用のギャラリー）だけ使う */
  failed?: boolean;
  onApply: (cmd: WorkspaceCommand) => void;
  onNavigate: (action: NavigateAction) => void;
  /** 幅をドラッグしている間の幅（px）。離すまで保存はしない */
  widthPx?: number;
  /** 並べ替えのドラッグの様子。`state` は持ち上げているカラム、`drop` は落とす位置の線 */
  drag?: { state?: "dragging"; drop?: "before" | "after" };
  /** ヘッダーのつかみ口に付けるポインタのイベント（並べ替え） */
  titleProps?: React.HTMLAttributes<HTMLDivElement>;
};

const REFRESH: Array<[number | null, string]> = [[null, "しない"], [60, "1 分ごと"], [300, "5 分ごと"], [900, "15 分ごと"]];

/** 範囲は `workspace/model.rs` の `ZOOM_MIN`・`ZOOM_MAX` と同じ */
const ZOOM = { min: 50, max: 300, step: 10, default: 100 };

const CHIP: Partial<Record<ColumnKind, string>> = { suspended: "休止中", discarded: "閉じています", failed: "オフライン", login: "未ログイン" };

export function ColumnFrame({ column, profileName, active, onActivate, otherSets = [], refreshesOften = false, status, notice, onCloseNotice, progress, failed, onApply, onNavigate, widthPx, drag, titleProps }: Props) {
  const kind = columnKind(column.site, status, failed);
  const [menuOpen, setMenuOpen] = useState(false);
  const url = status?.url || column.url;
  const auto = refreshLabel(column.auto_refresh_secs);
  const chip = CHIP[kind];
  const newItems = status?.new_items ?? 0;

  return (
    <section
      className="column" data-kind={kind} data-active={active || undefined} aria-current={active || undefined} onPointerDown={onActivate} data-column={column.id} data-dragging={drag?.state} data-drop={drag?.drop}
      style={{ width: widthPx ?? column.width_px }} aria-label={profileName}
    >
      <header className="column-header">
        <div className="column-title" {...titleProps}>
          <SiteMark site={column.site} home={column.home} size={22} />
          <span className="column-name">{profileName}</span>
          {status?.account && <span className="column-account" title="ページにログインしているアカウント">@{status.account}</span>}
          <span className="spacer" />
          {chip && <span className="chip" data-tone={kind === "failed" ? "danger" : undefined}>{chip}</span>}
          {auto && <span className="chip chip-plain"><IconClock />{auto}</span>}
          {newItems > 0 && <span className="chip chip-accent">{countLabel(column.site)} {newItems}</span>}
          <button className="icon-button" type="button" aria-label="カラムのメニュー" aria-expanded={menuOpen} onClick={() => setMenuOpen((o) => !o)}><IconMore /></button>
        </div>
        <div className="column-url" role={notice ? (notice.failed ? "alert" : "status") : undefined} data-mode={progress ? "progress" : notice ? "notice" : "url"} data-failed={notice?.failed || undefined}>
          {progress ? (
            <ProgressRow progress={progress} />
          ) : notice ? (
            <>
              <span className="notice-icon">{notice.failed ? <IconWarn size={14} /> : <IconCheck />}</span>
              <span className="url-text" title={notice.message}>{notice.message}</span>
              {notice.failed && <button className="icon-button small" type="button" aria-label="閉じる" onClick={onCloseNotice}><IconClose /></button>}
            </>
          ) : (
            <>
              <button className="icon-button small" type="button" aria-label="戻る" disabled={!status?.can_go_back} onClick={() => onNavigate({ type: "back" })}><IconBack /></button>
              <button className="icon-button small" type="button" aria-label="進む" disabled={!status?.can_go_forward} onClick={() => onNavigate({ type: "forward" })}><IconForward /></button>
              <button className="icon-button small" type="button" aria-label="再読み込み" onClick={() => onNavigate({ type: "reload" })}><IconReload /></button>
              <span className="url-text" title={url}>{displayUrl(url)}</span>
              {column.zoom_percent !== ZOOM.default && (
                <button className="url-zoom" type="button" title="100% に戻す" aria-label={`拡大率 ${column.zoom_percent}%。押すと 100% に戻す`} onClick={() => onApply({ type: "set_column_zoom", id: column.id, percent: ZOOM.default })}>{column.zoom_percent}%</button>
              )}
            </>
          )}
          {kind === "loading" && !progress && <span className="load-bar" role="progressbar" aria-label="読み込み中" />}
        </div>
        {menuOpen && (
          <ColumnMenu column={column} url={url} refreshesOften={refreshesOften} canStartHere={kind !== "login" && kind !== "failed"} otherSets={otherSets} onApply={onApply} onNavigate={onNavigate} onClose={() => setMenuOpen(false)} />
        )}
      </header>
      <div className="column-body" data-column-body={column.id}>
        <Placeholder kind={kind} onOpen={() => onNavigate({ type: "open", url })} onReload={() => onNavigate({ type: "reload" })} />
      </div>
    </section>
  );
}

function ProgressRow({ progress }: { progress: DownloadProgress }) {
  const { received_bytes: got, total_bytes: total } = progress;
  const ratio = total ? Math.min(1, got / total) : null;
  const mb = (n: number) => `${(n / 1_000_000).toFixed(1)} MB`;
  return (
    <>
      <span className="url-text">{progress.file_name}</span>
      <span className="progress-track" role="progressbar" aria-valuenow={ratio === null ? undefined : Math.round(ratio * 100)} aria-label="保存の進行状況">
        <span className="progress-fill" data-indeterminate={ratio === null} style={ratio === null ? undefined : { width: `${ratio * 100}%` }} />
      </span>
      <span className="progress-text">{total ? `${mb(got)} / ${mb(total)}` : mb(got)}</span>
    </>
  );
}

function Placeholder({ kind, onOpen, onReload }: { kind: ColumnKind; onOpen: () => void; onReload: () => void }) {
  if (kind === "discarded")
    return <Message icon={<IconBox />} title="閉じています" button="開き直す" onClick={onOpen} />;
  if (kind === "failed")
    return <Message icon={<IconWarn />} title="読み込めませんでした" button="再試行" onClick={onReload} />;
  if (kind === "suspended")
    return <Message title="休止中" />;
  return null;
}

function Message({ icon, title, text, button, onClick }: { icon?: React.ReactNode; title: string; text?: string; button?: string; onClick?: () => void }) {
  return (
    <div className="placeholder">
      {icon}
      <div className="placeholder-title">{title}</div>
      {text && <div className="placeholder-text">{text}</div>}
      {button && <button className="secondary" type="button" onClick={onClick}>{button}</button>}
    </div>
  );
}

function ColumnMenu({ column, url, refreshesOften, canStartHere, otherSets, onApply, onNavigate, onClose }: { column: Column; url: string; refreshesOften: boolean; canStartHere: boolean; otherSets: ColumnSet[]; onApply: (c: WorkspaceCommand) => void; onNavigate: (a: NavigateAction) => void; onClose: () => void }) {
  const { start_url: start } = column;
  const home = start ?? column.home;
  const startsHere = start !== undefined && displayUrl(start) === displayUrl(url);
  const startHint = startPageHint(column.site, url);
  const setStart = (page: string | null) => onApply({ type: "set_start_page", id: column.id, url: page });
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node) && !(e.target as Element).closest("[aria-label='カラムのメニュー']")) onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", key);
    // サイトを押したときは pointerdown が届かず、枠の UI が入力先を失うだけになる
    window.addEventListener("blur", onClose);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", key);
      window.removeEventListener("blur", onClose);
    };
  }, [onClose]);

  const zoom = (by: number) => onApply({ type: "set_column_zoom", id: column.id, percent: Math.round((column.zoom_percent + by) / ZOOM.step) * ZOOM.step });

  return (
    <div className="menu" role="menu" ref={ref} data-over-sites="">
      <div className="menu-label">自動更新</div>
      <div className="menu-row wrap" role="group" aria-label="自動更新">
        {REFRESH.map(([secs, label]) => (
          <button key={label} type="button" role="menuitemradio" aria-checked={column.auto_refresh_secs === secs} onClick={() => onApply({ type: "set_auto_refresh", id: column.id, every_secs: secs })}>{label}</button>
        ))}
      </div>
      {refreshesOften && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{X_REFRESH_WARNING}</span></div>}
      {notifyLabel(column.site) && (
        <label className="menu-check">
          <input type="checkbox" checked={column.notify && canNotify(column)} disabled={!canNotify(column)} onChange={(e) => onApply({ type: "set_notify", id: column.id, on: e.target.checked })} />{notifyLabel(column.site)}
        </label>
      )}
      <div className="menu-zoom" role="group" aria-label="拡大率">
        <span>拡大率</span>
        <button type="button" aria-label="縮小" disabled={column.zoom_percent <= ZOOM.min} onClick={() => zoom(-ZOOM.step)}>−</button>
        <button type="button" aria-label="100% に戻す" onClick={() => zoom(100 - column.zoom_percent)}>{column.zoom_percent}%</button>
        <button type="button" aria-label="拡大" disabled={column.zoom_percent >= ZOOM.max} onClick={() => zoom(ZOOM.step)}>＋</button>
      </div>
      <hr />
      <div className="menu-label">最初に開くページ</div>
      {start && (
        <div className="menu-start">
          <span title={start}>{displayUrl(start)}</span>
          <button type="button" role="menuitem" aria-label="最初に開くページの指定を解除" onClick={() => setStart(null)}>解除</button>
        </div>
      )}
      {!startsHere && <button className="menu-item" type="button" role="menuitem" disabled={!canStartHere} onClick={() => setStart(url)}>このページを最初に開く</button>}
      {startHint && <div className="menu-hint">{startHint}</div>}
      {otherSets.length > 0 && (
        <>
          <hr />
          <div className="menu-label">ほかのセット</div>
          <div className="menu-sets">
            {otherSets.map((s) => (
              <div key={s.id} className="menu-set" role="group" aria-label={s.name}>
                <span title={s.name}>{s.name}</span>
                <button type="button" role="menuitem" aria-label={`${s.name} に移動`} onClick={() => { onClose(); onApply({ type: "move_column_to_set", id: column.id, set: s.id }); }}>移動</button>
                <button type="button" role="menuitem" aria-label={`${s.name} にコピー`} onClick={() => { onClose(); onApply({ type: "copy_column_to_set", id: column.id, set: s.id }); }}>コピー</button>
              </div>
            ))}
          </div>
        </>
      )}
      <hr />
      {home && <button className="menu-item" type="button" role="menuitem" onClick={() => { onClose(); onNavigate({ type: "open", url: home }); }}>ホーム</button>}
      <button className="menu-danger" type="button" role="menuitem" onClick={() => { onClose(); onApply({ type: "remove_column", id: column.id }); }}>このカラムを閉じる</button>
    </div>
  );
}
