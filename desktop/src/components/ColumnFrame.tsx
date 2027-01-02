import { useEffect, useRef, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnSet } from "../bindings/ColumnSet";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Notice } from "../bindings/Notice";
import type { DownloadProgress } from "../bindings/DownloadProgress";
import type { NavigateAction } from "../bindings/NavigateAction";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { canNotify, columnKind, countBadge, displayUrl, notifyLabel, refreshLabel, refreshOptions, refreshWarning, saveLikedLabel, startPageHint, type ColumnKind } from "../columnView";
import { tr } from "../lang";
import type { IconSource } from "../state/useColumnIcon";
import { IconBack, IconBell, IconBox, IconCheck, IconClock, IconClose, IconFlag, IconForward, IconHeart, IconHome, IconImage, IconLayers, IconMore, IconReload, IconWarn, IconZoom } from "./Icons";
import { ColumnMark } from "./SiteMark";

type Props = {
  column: Column;
  profileName: string;
  /** 選択中（キーボード操作の対象） */
  active?: boolean;
  onActivate?: () => void;
  /** このカラムを移動・コピーできるセット */
  otherSets?: ColumnSet[];
  /** カラムをたくさん更新している（注意を出す） */
  refreshesOften?: boolean;
  status: ColumnStatus | undefined;
  notice?: Notice;
  onCloseNotice?: () => void;
  progress?: DownloadProgress;
  /** 失敗の表示を見せるとき（開発用のギャラリー）だけ使う */
  failed?: boolean;
  onApply: (cmd: WorkspaceCommand) => void;
  onNavigate: (action: NavigateAction) => void;
  onPickIcon: (from: IconSource) => void;
  /** 幅をドラッグしている間の幅（px）。離すまで保存はしない */
  widthPx?: number;
  /** 並べ替えのドラッグの様子。`state` は持ち上げているカラム、`drop` は落とす位置の線 */
  drag?: { state?: "dragging"; drop?: "before" | "after" };
  /** ヘッダーのつかみ口に付けるポインタのイベント（並べ替え） */
  titleProps?: React.HTMLAttributes<HTMLDivElement>;
};

/** 範囲は `workspace/model.rs` の `ZOOM_MIN`・`ZOOM_MAX` と同じ */
const ZOOM = { min: 50, max: 300, step: 10, default: 100 };

function chipLabel(kind: ColumnKind): string | null {
  switch (kind) {
    case "suspended": return tr("休止中", "Paused");
    case "discarded": return tr("閉じています", "Unloaded");
    case "failed": return tr("オフライン", "Offline");
    case "login": return tr("未ログイン", "Logged out");
    default: return null;
  }
}

export function ColumnFrame({ column, profileName, active, onActivate, otherSets = [], refreshesOften = false, status, notice, onCloseNotice, progress, failed, onApply, onNavigate, onPickIcon, widthPx, drag, titleProps }: Props) {
  const kind = columnKind(column.site, status, failed);
  const [menuOpen, setMenuOpen] = useState(false);
  const url = status?.url || column.url;
  const auto = refreshLabel(column.auto_refresh_secs);
  const chip = chipLabel(kind);
  const newItems = status?.new_items ?? 0;

  return (
    <section
      className="column" data-kind={kind} data-active={active || undefined} aria-current={active || undefined} onPointerDown={onActivate} data-column={column.id} data-dragging={drag?.state} data-drop={drag?.drop}
      style={{ width: widthPx ?? column.width_px }} aria-label={profileName}
    >
      <header className="column-header">
        <div className="column-title" {...titleProps}>
          <ColumnMark column={column} size={22} />
          <span className="column-name">{profileName}</span>
          {status?.account && <span className="column-account" title={tr("ページにログインしているアカウント", "Account logged in on this page")}>@{status.account}</span>}
          <span className="spacer" />
          {chip && <span className="chip" data-tone={kind === "failed" ? "danger" : undefined}>{chip}</span>}
          {auto && <span className="chip chip-plain"><IconClock />{auto}</span>}
          {newItems > 0 && <span className="chip chip-accent">{countBadge(column.site, newItems)}</span>}
          <button className="icon-button" type="button" data-menu-button="" aria-label={tr("カラムのメニュー", "Column menu")} aria-expanded={menuOpen} onClick={() => setMenuOpen((o) => !o)}><IconMore /></button>
        </div>
        <div className="column-url" role={notice ? (notice.failed ? "alert" : "status") : undefined} data-mode={progress ? "progress" : notice ? "notice" : "url"} data-failed={notice?.failed || undefined}>
          {progress ? (
            <ProgressRow progress={progress} />
          ) : notice ? (
            <>
              <span className="notice-icon">{notice.failed ? <IconWarn size={14} /> : <IconCheck />}</span>
              <span className="url-text" title={notice.message}>{notice.message}</span>
              {notice.failed && <button className="icon-button small" type="button" aria-label={tr("閉じる", "Close")} onClick={onCloseNotice}><IconClose /></button>}
            </>
          ) : (
            <>
              <button className="icon-button small" type="button" aria-label={tr("戻る", "Back")} disabled={!status?.can_go_back} onClick={() => onNavigate({ type: "back" })}><IconBack /></button>
              <button className="icon-button small" type="button" aria-label={tr("進む", "Forward")} disabled={!status?.can_go_forward} onClick={() => onNavigate({ type: "forward" })}><IconForward /></button>
              <button className="icon-button small" type="button" aria-label={tr("再読み込み", "Reload")} onClick={() => onNavigate({ type: "reload" })}><IconReload /></button>
              <span className="url-text" title={url}>{displayUrl(url)}</span>
              {column.zoom_percent !== ZOOM.default && (
                <button className="url-zoom" type="button" title={tr("100% に戻す", "Reset to 100%")} aria-label={tr(`拡大率 ${column.zoom_percent}%。押すと 100% に戻す`, `Zoom ${column.zoom_percent}%. Reset to 100%`)} onClick={() => onApply({ type: "set_column_zoom", id: column.id, percent: ZOOM.default })}>{column.zoom_percent}%</button>
              )}
            </>
          )}
          {kind === "loading" && !progress && <span className="load-bar" role="progressbar" aria-label={tr("読み込み中", "Loading")} />}
        </div>
        {menuOpen && (
          <ColumnMenu column={column} url={url} homeList={status?.home_list ?? null} refreshesOften={refreshesOften} canStartHere={kind !== "login" && kind !== "failed"} otherSets={otherSets} onApply={onApply} onNavigate={onNavigate} onPickIcon={onPickIcon} hasPage={kind === "live" || kind === "loading" || kind === "login"} onClose={() => setMenuOpen(false)} />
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
      <span className="progress-track" role="progressbar" aria-valuenow={ratio === null ? undefined : Math.round(ratio * 100)} aria-label={tr("保存の進行状況", "Save progress")}>
        <span className="progress-fill" data-indeterminate={ratio === null} style={ratio === null ? undefined : { width: `${ratio * 100}%` }} />
      </span>
      <span className="progress-text">{total ? `${mb(got)} / ${mb(total)}` : mb(got)}</span>
    </>
  );
}

function Placeholder({ kind, onOpen, onReload }: { kind: ColumnKind; onOpen: () => void; onReload: () => void }) {
  if (kind === "discarded")
    return <Message icon={<IconBox />} title={tr("閉じています", "Unloaded")} button={tr("開き直す", "Reopen")} onClick={onOpen} />;
  if (kind === "failed")
    return <Message icon={<IconWarn />} title={tr("読み込めませんでした", "Couldn’t load")} button={tr("再試行", "Try again")} onClick={onReload} />;
  if (kind === "suspended")
    return <Message title={tr("休止中", "Paused")} />;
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

function ColumnMenu({ column, url, homeList, refreshesOften, canStartHere, otherSets, onApply, onNavigate, onPickIcon, hasPage, onClose }: { column: Column; url: string; homeList: ColumnStatus["home_list"]; refreshesOften: boolean; canStartHere: boolean; otherSets: ColumnSet[]; onApply: (c: WorkspaceCommand) => void; onNavigate: (a: NavigateAction) => void; onPickIcon: (from: IconSource) => void; hasPage: boolean; onClose: () => void }) {
  const { start_url: start } = column;
  const home = start ?? column.home;
  const startsHere = start !== undefined && displayUrl(start) === displayUrl(url);
  const startHint = startPageHint(column.site, url);
  const list = startHint ? homeList : null; // ホームを離れた直後は、前の値が残っていることがある
  const listHint = list?.url === null ? tr("このリストはまだ指定できません。再読み込みして、タブを選び直してください", "This list can’t be set yet. Reload, then pick its tab again.") : undefined;
  const setStart = (page: string | null) => onApply({ type: "set_start_page", id: column.id, url: page });
  const ref = useRef<HTMLDivElement>(null);
  // 端で一部だけ見えているカラムでも、メニューが切れないようにカラムの列を動かす
  useEffect(() => {
    // 値を返さない。新しい WebView2 では Promise が返り、後始末の関数と間違えられる
    void ref.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, []);
  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node) && !(e.target as Element).closest("[data-menu-button]")) onClose();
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
      <MenuRow icon={<IconClock size={16} />} label={tr("自動更新", "Auto-refresh")}>
        <div className="menu-segments" role="group" aria-label={tr("自動更新", "Auto-refresh")}>
          {refreshOptions().map(([secs, label]) => (
            <button key={label} type="button" role="menuitemradio" aria-checked={column.auto_refresh_secs === secs} onClick={() => onApply({ type: "set_auto_refresh", id: column.id, every_secs: secs })}>{label}</button>
          ))}
        </div>
      </MenuRow>
      {refreshesOften && <div className="refresh-warning" role="status"><IconWarn size={14} /><span>{refreshWarning()}</span></div>}
      {notifyLabel(column.site) && (
        <label className="menu-line menu-check">
          <IconBell /><span className="menu-text">{notifyLabel(column.site)}</span>
          <input type="checkbox" checked={column.notify && canNotify(column)} disabled={!canNotify(column)} onChange={(e) => onApply({ type: "set_notify", id: column.id, on: e.target.checked })} />
        </label>
      )}
      {saveLikedLabel(column.site) && (
        <label className="menu-line menu-check">
          <IconHeart /><span className="menu-text">{saveLikedLabel(column.site)}</span>
          <input type="checkbox" checked={column.save_liked ?? false} onChange={(e) => onApply({ type: "set_save_liked", id: column.id, on: e.target.checked })} />
        </label>
      )}
      <MenuRow className="menu-zoom" icon={<IconZoom />} label={tr("拡大率", "Zoom")} group>
        <button type="button" aria-label={tr("縮小", "Zoom out")} disabled={column.zoom_percent <= ZOOM.min} onClick={() => zoom(-ZOOM.step)}>−</button>
        <button type="button" className="plain" aria-label={tr("100% に戻す", "Reset to 100%")} onClick={() => zoom(100 - column.zoom_percent)}>{column.zoom_percent}%</button>
        <button type="button" aria-label={tr("拡大", "Zoom in")} disabled={column.zoom_percent >= ZOOM.max} onClick={() => zoom(ZOOM.step)}>＋</button>
      </MenuRow>
      {start && (
        <MenuRow icon={<IconFlag />} label={tr("最初に開くページ", "Start page")} note={displayUrl(start)}>
          <button type="button" role="menuitem" aria-label={tr("最初に開くページの指定を解除", "Clear start page")} onClick={() => setStart(null)}>{tr("解除", "Clear")}</button>
        </MenuRow>
      )}
      {list && (list.url === null || list.url !== start) && <MenuItem icon={<IconFlag />} label={tr("表示中のリストを最初に開く", "Set this list as start page")} note={listHint} disabled={list.url === null} onClick={() => setStart(list.url)} />}
      {!list && !startsHere && <MenuItem icon={<IconFlag />} label={startHint ? tr("ホームを最初に開く", "Set Home as start page") : tr("このページを最初に開く", "Set as start page")} note={startHint ?? undefined} disabled={!canStartHere} onClick={() => setStart(url)} />}
      {!list && startsHere && startHint && <div className="menu-hint">{startHint}</div>}
      <MenuRow className="icon-row" icon={<IconImage />} label={tr("アイコン", "Icon")} group>
        <button type="button" role="menuitem" onClick={() => { onClose(); onPickIcon("file"); }}>{tr("画像を選ぶ", "Choose image")}</button>
        <button type="button" role="menuitem" disabled={!hasPage} onClick={() => { onClose(); onPickIcon("favicon"); }}>{tr("ファビコン", "Site favicon")}</button>
        {column.icon && <button type="button" role="menuitem" onClick={() => onPickIcon("none")}>{tr("元に戻す", "Reset")}</button>}
      </MenuRow>
      {otherSets.length > 0 && (
        <div className="menu-sets">
          {otherSets.map((s) => (
            <MenuRow key={s.id} icon={<IconLayers />} label={s.name} note={tr("ほかのセット", "Other sets")} group>
              <button type="button" role="menuitem" aria-label={tr(`${s.name} に移動`, `Move to ${s.name}`)} onClick={() => { onClose(); onApply({ type: "move_column_to_set", id: column.id, set: s.id }); }}>{tr("移動", "Move")}</button>
              <button type="button" role="menuitem" aria-label={tr(`${s.name} にコピー`, `Copy to ${s.name}`)} onClick={() => { onClose(); onApply({ type: "copy_column_to_set", id: column.id, set: s.id }); }}>{tr("コピー", "Copy")}</button>
            </MenuRow>
          ))}
        </div>
      )}
      {home && <MenuItem icon={<IconHome />} label={tr("ホーム", "Home")} onClick={() => { onClose(); onNavigate({ type: "open", url: home }); }} />}
      <button className="menu-danger" type="button" role="menuitem" onClick={() => { onClose(); onApply({ type: "remove_column", id: column.id }); }}><IconClose />{tr("このカラムを閉じる", "Close column")}</button>
    </div>
  );
}

type RowProps = { icon: React.ReactNode; label: string; note?: string };

function MenuText({ label, note }: Omit<RowProps, "icon">) {
  return <span className="menu-text"><span title={label}>{label}</span>{note && <small title={note}>{note}</small>}</span>;
}

/** メニューの 1 行。右に入らないボタンは、下の行に回る */
function MenuRow({ icon, label, note, className = "", group, children }: RowProps & { className?: string; group?: boolean; children: React.ReactNode }) {
  return (
    <div className={`menu-line ${className}`} role={group ? "group" : undefined} aria-label={group ? label : undefined}>
      {icon}
      <div className="menu-cells"><MenuText label={label} note={note} /><div className="menu-controls">{children}</div></div>
    </div>
  );
}

function MenuItem({ icon, label, note, disabled, onClick }: RowProps & { disabled?: boolean; onClick: () => void }) {
  return <button className="menu-line menu-item" type="button" role="menuitem" disabled={disabled} onClick={onClick}>{icon}<MenuText label={label} note={note} /></button>;
}
