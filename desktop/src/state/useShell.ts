import { useCallback, useEffect, useRef, useState } from "react";
import type { ColumnId } from "../bindings/ColumnId";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { DownloadProgress } from "../bindings/DownloadProgress";
import type { LaterList } from "../bindings/LaterList";
import type { Notice } from "../bindings/Notice";
import type { SharedProfile } from "../bindings/SharedProfile";
import type { UpdateState } from "../bindings/UpdateState";
import type { Workspace } from "../bindings/Workspace";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { getBackend } from "../ipc";
import { followLanguage, setOsLang } from "../lang";

export const NOTICE_MS = 3000;
const PROGRESS_IDLE_MS = 8000;

export type Shell = {
  workspace: Workspace | null;
  statuses: Record<ColumnId, ColumnStatus>;
  /** カラムのヘッダーに 3 秒出す知らせ。保存の失敗は閉じるまで出す */
  notices: Record<ColumnId, Notice>;
  closeNotice: (id: ColumnId) => void;
  /** 枠の UI の中で起きたことの知らせ。Rust からのものと同じ出し方をする */
  showNotice: (n: Notice) => void;
  /** バーに出す、カラムに結び付かない知らせ */
  globalNotice: string | null;
  progress: Record<ColumnId, DownloadProgress>;
  update: UpdateState;
  /** 「あとで見る」の一覧。新しい順 */
  readLater: LaterList;
  /** つないだスマホにあるプロファイル */
  phoneProfiles: SharedProfile[];
  apply: (cmd: WorkspaceCommand) => Promise<void>;
  /** 次の `workspace_changed` のうち条件に合うものを待つ（新しいプロファイルの ID を知るのに使う） */
  nextWorkspace: (pred: (w: Workspace) => boolean) => Promise<Workspace>;
};

/** Rust から届くイベントを受けて描くための入れ物。状態の持ち主は Rust なので、ここでは写しを持つだけ */
export function useShell(): Shell {
  const [workspace, setWorkspace] = useState<Workspace | null>(null);
  const [statuses, setStatuses] = useState<Shell["statuses"]>({});
  const [notices, setNotices] = useState<Shell["notices"]>({});
  const [globalNotice, setGlobalNotice] = useState<string | null>(null);
  const [progress, setProgress] = useState<Shell["progress"]>({});
  const [update, setUpdate] = useState<UpdateState>({ type: "none" });
  const [readLater, setReadLater] = useState<LaterList>({ posts: [], tags: [], manual: false });
  const [phoneProfiles, setPhoneProfiles] = useState<SharedProfile[]>([]);
  const waiters = useRef<Array<{ pred: (w: Workspace) => boolean; resolve: (w: Workspace) => void }>>([]);
  const timers = useRef<Record<string, number>>({});

  const later = useCallback((key: string, ms: number, fn: () => void) => {
    window.clearTimeout(timers.current[key]);
    timers.current[key] = window.setTimeout(fn, ms);
  }, []);

  const closeNotice = useCallback((id: ColumnId) => setNotices(({ [id]: _, ...rest }) => rest), []);

  const showNotice = useCallback((n: Notice) => {
    if (n.column === null) {
      setGlobalNotice(n.message);
      later("global", NOTICE_MS, () => setGlobalNotice(null));
      return;
    }
    const id = n.column;
    setNotices((m) => ({ ...m, [id]: n }));
    // 進み具合は知らせと同じ場所に出る。保存の結果が届いたら、進み具合を片付けて結果を見せる
    setProgress(({ [id]: _, ...rest }) => rest);
    if (n.failed) window.clearTimeout(timers.current[`n:${id}`]);
    else later(`n:${id}`, NOTICE_MS, () => closeNotice(id));
  }, [later, closeNotice]);

  useEffect(() => {
    let disposed = false;
    const unlisten: Array<() => void> = [];
    const onWorkspace = (w: Workspace) => {
      followLanguage(w.settings.language);
      setWorkspace(w);
      waiters.current = waiters.current.filter((x) => (x.pred(w) ? (x.resolve(w), false) : true));
    };
    void (async () => {
      const b = await getBackend();
      setOsLang(await b.getOsLang());
      const subs = await Promise.all([
        b.listen("workspace_changed", onWorkspace),
        b.listen("column_status", (s) => setStatuses((m) => ({ ...m, [s.column]: s }))),
        b.listen("notice", showNotice),
        b.listen("update", setUpdate),
        b.listen("read_later", setReadLater),
        b.listen("sync", (s) => setPhoneProfiles(s.profiles)),
        b.listen("download_progress", (p) => {
          setProgress((m) => ({ ...m, [p.column]: p }));
          const done = p.total_bytes !== null && p.received_bytes >= p.total_bytes;
          later(`p:${p.column}`, done ? NOTICE_MS : PROGRESS_IDLE_MS, () =>
            setProgress(({ [p.column]: _, ...rest }) => rest),
          );
        }),
      ]);
      if (disposed) subs.forEach((u) => u());
      else unlisten.push(...subs);
      const w = await b.getWorkspace();
      if (!disposed) onWorkspace(w);
      const saved = await b.getReadLater();
      if (!disposed) setReadLater(saved);
      const sync = await b.getSync();
      if (!disposed) setPhoneProfiles(sync.profiles);
      const u = await b.getUpdate();
      if (!disposed) setUpdate(u);
    })();
    const t = timers.current;
    return () => {
      disposed = true;
      unlisten.forEach((u) => u());
      Object.values(t).forEach((id) => window.clearTimeout(id));
    };
  }, [later, showNotice]);

  const apply = useCallback(async (cmd: WorkspaceCommand) => (await getBackend()).apply(cmd), []);
  const nextWorkspace = useCallback(
    (pred: (w: Workspace) => boolean) => new Promise<Workspace>((resolve) => waiters.current.push({ pred, resolve })),
    [],
  );

  return { workspace, statuses, notices, closeNotice, showNotice, globalNotice, progress, update, readLater, phoneProfiles, apply, nextWorkspace };
}
