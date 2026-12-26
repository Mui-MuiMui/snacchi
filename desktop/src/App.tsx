import { useCallback, useEffect, useRef, useState } from "react";
import type { ConfirmOpen } from "./bindings/ConfirmOpen";
import type { PickedSettings } from "./bindings/PickedSettings";
import type { SettingsFile } from "./bindings/SettingsFile";
import type { SiteId } from "./bindings/SiteId";
import type { UpdateState } from "./bindings/UpdateState";
import { AddColumnDialog, type AddColumnChoice } from "./components/AddColumnDialog";
import { BottomBar } from "./components/BottomBar";
import { ChooseColumnDialog } from "./components/ChooseColumnDialog";
import { Columns } from "./components/Columns";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { EmptyState } from "./components/EmptyState";
import { SettingsView } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import { getBackend } from "./ipc";
import { useShell } from "./state/useShell";
import { applyTheme } from "./theme";

/** `url` があれば、カラムを足したあとにそれを開く */
type Dialog = { kind: "add"; site?: SiteId; url?: string } | { kind: "choose"; site: SiteId; url: string } | { kind: "open"; target: ConfirmOpen } | { kind: "import"; picked: PickedSettings } | null;

export function App() {
  const shell = useShell();
  const { workspace, statuses, update, apply, nextWorkspace } = shell;
  const [dialog, setDialog] = useState<Dialog>(null);
  /** 閉じた、更新の確かめと失敗の知らせ。次の状態が届いたら、また出す */
  const [closedUpdate, setClosedUpdate] = useState<UpdateState | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const scroller = useRef<HTMLElement | null>(null);

  // 枠の UI を押したら、最小化から戻したときにサイトへ入力先を戻さない（Rust が最後のサイトの入力先を覚えているため）
  useEffect(() => {
    const onDown = () => void getBackend().then((b) => b.shellClicked());
    document.addEventListener("pointerdown", onDown, true);
    return () => document.removeEventListener("pointerdown", onDown, true);
  }, []);

  const startUpdate = (loseDrafts: boolean) => {
    setClosedUpdate(update);
    void getBackend().then((b) => b.startUpdate(loseDrafts));
  };
  const postponeUpdate = () => {
    setClosedUpdate(update);
    void getBackend().then((b) => b.postponeUpdate());
  };
  const updateDialog = dialog === null && update !== closedUpdate ? update : null;

  const theme = workspace?.settings.theme ?? "system";
  useEffect(() => applyTheme(theme), [theme]);

  const jump = useCallback((id: string) => {
    setSettingsOpen(false);
    requestAnimationFrame(() =>
      scroller.current?.querySelector(`[data-column-body="${CSS.escape(id)}"]`)?.closest(".column")?.scrollIntoView({ behavior: "smooth", inline: "nearest", block: "nearest" }),
    );
  }, []);

  const open = useCallback(({ column, url }: ConfirmOpen) => {
    setDialog(null);
    void getBackend().then((b) => b.navigate(column, { type: "open", url }));
    jump(column);
  }, [jump]);
  const openCopied = useCallback(async () => {
    const r = await (await getBackend()).openCopiedUrl();
    if (r.type === "no_column") setDialog({ kind: "add", site: r.site, url: r.url });
    if (r.type === "choose") setDialog({ kind: "choose", site: r.site, url: r.url });
  }, []);
  const choose = useCallback((column: string, url: string) => {
    setDialog(null);
    void getBackend().then((b) => b.openUrl(column, url));
  }, []);

  const importFile = useCallback(async (file: SettingsFile) => {
    setDialog(null);
    await apply({ type: "import", file });
    setSettingsOpen(false);
  }, [apply]);
  const pickImport = async () => {
    const picked = await (await getBackend()).pickSettingsFile();
    if (!picked) return;
    if (picked.closes) setDialog({ kind: "import", picked });
    else await importFile(picked.file);
  };

  // 通知が押されたら、そのカラムまでスクロールする（ウィンドウを前に出すのは Rust）
  useEffect(() => {
    let off: (() => void) | undefined;
    let disposed = false;
    void getBackend()
      .then((b) => Promise.all([b.listen("focus_column", jump), b.listen("confirm_open", (target) => setDialog({ kind: "open", target }))]))
      .then((all) => {
        const u = () => all.forEach((f) => f());
        if (disposed) u();
        else off = u;
      });
    return () => {
      disposed = true;
      off?.();
    };
  }, [jump]);

  const add = useCallback(async (choice: AddColumnChoice, url?: string, urlSite?: SiteId) => {
    setDialog(null);
    const had = new Set(workspace?.columns.map((c) => c.id));
    // 途中で別のサイトを選び直したら、その URL は開かない
    const addColumn = async (profile: string) => {
      const added = nextWorkspace((w) => w.columns.some((c) => !had.has(c.id)));
      await apply(choice.site === "web" ? { type: "add_web_column", url: choice.address, profile } : { type: "add_column", site: choice.site, profile });
      const column = (await added).columns.find((c) => !had.has(c.id));
      if (column && url && choice.site === urlSite) open({ column: column.id, url });
    };
    if ("profile" in choice) return addColumn(choice.profile);
    // 新しいプロファイルの ID は Rust が決めるので、`workspace_changed` で届くのを待ってからカラムを足す
    const known = new Set(workspace?.profiles.map((p) => p.id));
    const made = nextWorkspace((w) => w.profiles.some((p) => !known.has(p.id) && p.site === choice.site && p.name === choice.newProfileName));
    await apply({ type: "create_profile", site: choice.site, name: choice.newProfileName });
    const created = (await made).profiles.find((p) => !known.has(p.id) && p.site === choice.site && p.name === choice.newProfileName);
    if (created) await addColumn(created.id);
  }, [apply, nextWorkspace, workspace, open]);

  if (!workspace) return <div className="app" aria-busy="true" />;
  const columns = workspace.columns;
  const suspended = columns.filter((c) => statuses[c.id]?.lifecycle !== "live" && statuses[c.id] !== undefined).length;

  return (
    <div className="app">
      <Sidebar
        columns={columns}
        profiles={workspace.profiles}
        statuses={statuses}
        settingsOpen={settingsOpen}
        update={update}
        onJump={jump}
        onAdd={() => setDialog({ kind: "add" })}
        onOpenCopied={() => void openCopied()}
        onSettings={() => setSettingsOpen((o) => !o)}
      />
      <div className="main">
        {settingsOpen && <SettingsView workspace={workspace} update={update} onApply={(c) => void apply(c)} onUpdate={() => startUpdate(false)} onImport={() => void pickImport()} onClose={() => setSettingsOpen(false)} />}
        <Columns shell={shell} columns={columns} scroller={scroller} visible={!settingsOpen && columns.length > 0} />
        {!settingsOpen && columns.length === 0 && <EmptyState onPick={(site) => setDialog({ kind: "add", site })} />}
        {(settingsOpen || columns.length === 0) && shell.globalNotice && (
          <footer className="bottom-bar"><span className="bottom-text" role="status">{shell.globalNotice}</span></footer>
        )}
        {!settingsOpen && columns.length > 0 && (
          <BottomBar scroller={scroller} columnCount={columns.length} suspendedCount={suspended} notice={shell.globalNotice} />
        )}
      </div>
      {dialog?.kind === "add" && (
        <AddColumnDialog
          profiles={workspace.profiles} initialSite={dialog.site} onSubmit={(c) => void add(c, dialog.url, dialog.site)}
          onSupported={(site, url) => setDialog({ kind: "add", site, url })} onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === "choose" && (
        <ChooseColumnDialog columns={columns.filter((c) => c.site === dialog.site)} profiles={workspace.profiles} statuses={statuses} onPick={(id) => choose(id, dialog.url)} onClose={() => setDialog(null)} />
      )}
      {dialog?.kind === "open" && (
        <ConfirmDialog title="入力中の文章があります" text="別のページを開くと消えます。" action="開く" onConfirm={() => open(dialog.target)} onClose={() => setDialog(null)} />
      )}
      {dialog?.kind === "import" && (
        <ConfirmDialog
          title="カラムと設定を入れ替えますか？" text={`今の ${dialog.picked.closes} カラム${dialog.picked.closes_hidden ? `（このバージョンでは開けない ${dialog.picked.closes_hidden} カラムを含む）` : ""}を閉じて、ファイルの ${dialog.picked.opens} カラムを開きます。入力中の文章があれば消えます。`} action="入れ替える"
          onConfirm={() => void importFile(dialog.picked.file)} onClose={() => setDialog(null)}
        />
      )}
      {updateDialog?.type === "available" && updateDialog.ask && (
        <ConfirmDialog title={`新しいバージョン ${updateDialog.version}`} text="更新すると、アプリが再起動します。" action="更新する" later={{ label: "あとで", onClick: postponeUpdate }} onConfirm={() => startUpdate(false)} onClose={() => setClosedUpdate(update)} />
      )}
      {updateDialog?.type === "draft" && (
        <ConfirmDialog title="入力中の文章があります" text="更新すると消えます。" action="更新" onConfirm={() => startUpdate(true)} onClose={() => setClosedUpdate(update)} />
      )}
      {updateDialog?.type === "failed" && (
        <ConfirmDialog title="更新できませんでした" text={updateDialog.message} action="再試行" onConfirm={() => startUpdate(false)} onClose={() => setClosedUpdate(update)} />
      )}
    </div>
  );
}
