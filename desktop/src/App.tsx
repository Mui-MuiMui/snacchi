import { useCallback, useEffect, useRef, useState } from "react";
import type { SiteId } from "./bindings/SiteId";
import { AddColumnDialog, type AddColumnChoice } from "./components/AddColumnDialog";
import { BottomBar } from "./components/BottomBar";
import { Columns } from "./components/Columns";
import { EmptyState } from "./components/EmptyState";
import { SettingsView } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import { getBackend } from "./ipc";
import { useShell } from "./state/useShell";
import { applyTheme } from "./theme";

type Dialog = { kind: "add"; site?: SiteId } | null;

export function App() {
  const shell = useShell();
  const { workspace, statuses, apply, nextWorkspace } = shell;
  const [dialog, setDialog] = useState<Dialog>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const scroller = useRef<HTMLElement | null>(null);

  // 枠の UI を押したら、最小化から戻したときにサイトへ入力先を戻さない（Rust が最後のサイトの入力先を覚えているため）
  useEffect(() => {
    const onDown = () => void getBackend().then((b) => b.shellClicked());
    document.addEventListener("pointerdown", onDown, true);
    return () => document.removeEventListener("pointerdown", onDown, true);
  }, []);

  const theme = workspace?.settings.theme ?? "system";
  useEffect(() => applyTheme(theme), [theme]);

  const jump = useCallback((id: string) => {
    setSettingsOpen(false);
    requestAnimationFrame(() =>
      scroller.current?.querySelector(`[data-column-body="${CSS.escape(id)}"]`)?.closest(".column")?.scrollIntoView({ behavior: "smooth", inline: "nearest", block: "nearest" }),
    );
  }, []);

  // 通知が押されたら、そのカラムまでスクロールする（ウィンドウを前に出すのは Rust）
  useEffect(() => {
    let off: (() => void) | undefined;
    let disposed = false;
    void getBackend()
      .then((b) => b.listen("focus_column", jump))
      .then((u) => (disposed ? u() : (off = u)));
    return () => {
      disposed = true;
      off?.();
    };
  }, [jump]);

  const add = useCallback(async (choice: AddColumnChoice) => {
    setDialog(null);
    if ("profile" in choice) return apply({ type: "add_column", site: choice.site, profile: choice.profile });
    // 新しいプロファイルの ID は Rust が決めるので、`workspace_changed` で届くのを待ってからカラムを足す
    const known = new Set(workspace?.profiles.map((p) => p.id));
    const made = nextWorkspace((w) => w.profiles.some((p) => !known.has(p.id) && p.site === choice.site && p.name === choice.newProfileName));
    await apply({ type: "create_profile", site: choice.site, name: choice.newProfileName });
    const created = (await made).profiles.find((p) => !known.has(p.id) && p.site === choice.site && p.name === choice.newProfileName);
    if (created) await apply({ type: "add_column", site: choice.site, profile: created.id });
  }, [apply, nextWorkspace, workspace]);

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
        onJump={jump}
        onAdd={() => setDialog({ kind: "add" })}
        onSettings={() => setSettingsOpen((o) => !o)}
      />
      <div className="main">
        {settingsOpen && <SettingsView workspace={workspace} onApply={(c) => void apply(c)} onClose={() => setSettingsOpen(false)} />}
        <Columns shell={shell} columns={columns} scroller={scroller} visible={!settingsOpen && columns.length > 0} />
        {!settingsOpen && columns.length === 0 && <EmptyState onPick={(site) => setDialog({ kind: "add", site })} />}
        {!settingsOpen && columns.length > 0 && (
          <BottomBar scroller={scroller} columnCount={columns.length} suspendedCount={suspended} notice={shell.globalNotice} />
        )}
      </div>
      {dialog?.kind === "add" && (
        <AddColumnDialog profiles={workspace.profiles} initialSite={dialog.site} onSubmit={(c) => void add(c)} onClose={() => setDialog(null)} />
      )}
    </div>
  );
}
