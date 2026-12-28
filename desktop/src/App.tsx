import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CopiedUrl } from "./bindings/CopiedUrl";
import type { ConfirmOpen } from "./bindings/ConfirmOpen";
import type { PickedSettings } from "./bindings/PickedSettings";
import type { SettingsFile } from "./bindings/SettingsFile";
import type { Shortcut } from "./bindings/Shortcut";
import type { SiteId } from "./bindings/SiteId";
import type { UpdateState } from "./bindings/UpdateState";
import type { Workspace } from "./bindings/Workspace";
import { AddColumnDialog, type AddColumnChoice } from "./components/AddColumnDialog";
import { BottomBar } from "./components/BottomBar";
import { ChooseColumnDialog } from "./components/ChooseColumnDialog";
import { Columns } from "./components/Columns";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { EmptyState } from "./components/EmptyState";
import { ReuseColumnsDialog } from "./components/ReuseColumnsDialog";
import { SetTabs } from "./components/SetTabs";
import { SettingsView } from "./components/SettingsView";
import { ComposeDialog, type ComposeState } from "./components/ComposeDialog";
import { SearchDialog } from "./components/SearchDialog";
import { NO_CHOICE, type SiteChoice } from "./components/SitePicker";
import { ReadLaterView } from "./components/ReadLaterView";
import { Sidebar, type Pane } from "./components/Sidebar";
import { canPost, canSearch, reusable } from "./columnView";
import { getBackend } from "./ipc";
import { plural, tr } from "./lang";
import { useOverlay } from "./state/useOverlay";
import { useShell } from "./state/useShell";
import { applyTheme, siteName } from "./theme";

/** `url` があれば、カラムを足したあとにそれを開く。`set` は足す先で、なければ今のセット。`targets` は 1 つずつ確かめる */
type Dialog = { kind: "add"; site?: SiteId; url?: string; set?: string } | { kind: "reuse"; set: string } | { kind: "choose"; columns: string[]; url: string; reason: string | null } | { kind: "open"; targets: ConfirmOpen[] } | { kind: "search" } | { kind: "compose" } | { kind: "reload"; column: string } | { kind: "import"; picked: PickedSettings } | null;

function importText({ closes, closes_hidden: hidden, opens }: PickedSettings): string {
  return tr(
    `今の ${closes} カラム${hidden ? `（このバージョンでは開けない ${hidden} カラムを含む）` : ""}を閉じて、ファイルの ${opens} カラムを開きます。入力中の文章があれば消えます。`,
    `This closes your ${plural(closes, "column")}${hidden ? ` (including ${hidden} this version can’t open)` : ""} and opens ${opens} from the file. Any unsent text will be lost.`,
  );
}

function openText({ columns, profiles }: Workspace, id: string): string {
  const column = columns.find((c) => c.id === id);
  const name = column && `${siteName(column.site)}${tr("「", " “")}${profiles.find((p) => p.id === column.profile)?.name ?? ""}${tr("」", "”")}`;
  return name ? tr(`${name}で別のページを開くと消えます。`, `Opening another page in ${name} will discard it.`) : tr("別のページを開くと消えます。", "Opening another page will discard it.");
}

export function App() {
  const shell = useShell();
  const { workspace, statuses, update, readLater, apply, nextWorkspace } = shell;
  const [dialog, setDialog] = useState<Dialog>(null);
  /** 閉じた、更新の確かめと失敗の知らせ。次の状態が届いたら、また出す */
  const [closedUpdate, setClosedUpdate] = useState<UpdateState | null>(null);
  const [pane, setPane] = useState<Pane>(null);
  const togglePane = (p: Pane) => setPane((now) => (now === p ? null : p));
  const scroller = useRef<HTMLElement | null>(null);
  // 2 つの画面を行き来する間に、サイトのページが一瞬出ないようにする
  useOverlay(dialog?.kind === "add" || dialog?.kind === "reuse");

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
  const updateDialogOpen = updateDialog?.type === "draft" || updateDialog?.type === "failed" || (updateDialog?.type === "available" && updateDialog.ask);

  const theme = workspace?.settings.theme ?? "system";
  useEffect(() => applyTheme(theme), [theme]);

  const current = workspace?.current_set;
  const columnsShown = pane === null && !!workspace?.columns.some((c) => c.set === current);
  /** 別のセットを見ている間の、横スクロールの位置 */
  const scrolled = useRef<Record<string, number>>({});
  const switchSet = useCallback((id: string) => {
    void apply({ type: "switch_set", id });
  }, [apply]);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!current || !el || !columnsShown) return;
    el.scrollTo({ left: scrolled.current[current] ?? 0 });
    // 切り替えは Rust からも起きるので、動かすたびに覚えておく
    const keep = () => { scrolled.current[current] = el.scrollLeft; };
    el.addEventListener("scroll", keep, { passive: true });
    return () => el.removeEventListener("scroll", keep);
  }, [current, columnsShown]);

  /** 見せるカラム。別のセットにあれば切り替え、描かれてからスクロールする */
  const [target, setTarget] = useState<string | null>(null);
  const jump = useCallback((id: string) => {
    setPane(null);
    setTarget(id);
  }, []);
  const targetSet = target === null ? undefined : workspace?.columns.find((c) => c.id === target)?.set;
  useEffect(() => {
    if (target === null) return;
    if (!targetSet) return setTarget(null); // もう閉じたカラム
    if (targetSet !== current) return switchSet(targetSet);
    scroller.current?.querySelector(`[data-column-body="${CSS.escape(target)}"]`)?.closest(".column")?.scrollIntoView({ behavior: "smooth", inline: "nearest", block: "nearest" });
    setTarget(null);
  }, [target, targetSet, current, switchSet]);

  const open = useCallback(({ column, action }: ConfirmOpen) => {
    void getBackend().then((b) => b.navigate(column, action));
    jump(column);
  }, [jump]);
  const nextOpen = () => setDialog((d) => (d?.kind === "open" && d.targets.length > 1 ? { kind: "open", targets: d.targets.slice(1) } : null));
  const [searchChoice, setSearchChoice] = useState<SiteChoice>(NO_CHOICE);
  const search = (query: string, targets: string[], choice: SiteChoice) => {
    setDialog(null);
    setSearchChoice(choice);
    void getBackend().then((b) => b.search(targets, query));
    activate(targets[0]!);
    jump(targets[0]!);
  };
  const [composing, setComposing] = useState<ComposeState>({ text: "", choice: NO_CHOICE });
  const compose = (state: ComposeState, targets: string[]) => {
    setDialog(null);
    setComposing(state);
    void getBackend().then((b) => b.compose(targets, state.text.trim()));
    activate(targets[0]!);
    jump(targets[0]!);
  };
  const openFound = useCallback((r: CopiedUrl) => {
    if (r.type === "no_column") setDialog({ kind: "add", site: r.site, url: r.url });
    if (r.type === "choose") setDialog({ kind: "choose", columns: r.columns, url: r.url, reason: r.reason });
  }, []);
  /** 起動のときに渡された URL が、まだあるかもしれない */
  const [launched, setLaunched] = useState(false);
  const openCopied = async () => openFound(await (await getBackend()).openCopiedUrl());
  const openLater = async (url: string) => openFound(await (await getBackend()).openReadLater(url));
  const choose = useCallback((column: string, url: string) => {
    setDialog(null);
    void getBackend().then((b) => b.openUrl(column, url));
  }, []);

  const importFile = useCallback(async (file: SettingsFile) => {
    setDialog(null);
    await apply({ type: "import", file });
    setPane(null);
  }, [apply]);
  const pickImport = async () => {
    const picked = await (await getBackend()).pickSettingsFile();
    if (!picked) return;
    if (picked.closes) setDialog({ kind: "import", picked });
    else await importFile(picked.file);
  };

  /** セットごとの、選んだカラム。まだなければ先頭を選んだことにする */
  const [picked, setPicked] = useState<Record<string, string>>({});
  const columnsIn = (set: string | undefined) => workspace?.columns.filter((c) => c.set === set) ?? [];
  const activeIn = (set: string | undefined) => {
    const all = columnsIn(set);
    return (all.find((c) => c.id === picked[set ?? ""]) ?? all[0])?.id;
  };
  const active = activeIn(current);
  const activate = (id: string) => {
    const set = workspace?.columns.find((c) => c.id === id)?.set;
    if (set) setPicked((p) => (p[set] === id ? p : { ...p, [set]: id }));
  };
  const goTo = (id: string) => {
    activate(id);
    jump(id);
    void getBackend().then((b) => b.focusColumn(id));
  };
  const focusShell = () => void getBackend().then((b) => b.focusShell());

  const onShortcut = (s: Shortcut) => {
    if (dialog !== null || updateDialogOpen || !workspace) return;
    const columns = columnsIn(current);
    const step = (by: number) => {
      const next = columns[(columns.findIndex((c) => c.id === active) + by + columns.length) % columns.length];
      if (next) goTo(next.id);
    };
    switch (s.type) {
      case "column": {
        const c = columns[s.number - 1];
        return c && goTo(c.id);
      }
      case "next_column": return step(1);
      case "previous_column": return step(-1);
      case "reload":
        if (!active || pane !== null) return;
        jump(active); // 画面の外なら、何を再読み込みしたか分かるように見せる
        void getBackend().then((b) => b.reloadColumn(active));
        return;
      case "add_column":
        focusShell();
        return setDialog({ kind: "add" });
      case "next_set":
      case "previous_set": {
        const { sets } = workspace;
        const by = s.type === "next_set" ? 1 : -1;
        const set = sets[(sets.findIndex((x) => x.id === current) + by + sets.length) % sets.length]?.id;
        if (!set || set === current) return;
        const to = activeIn(set);
        if (to) return goTo(to);
        setPane(null);
        focusShell();
        return switchSet(set);
      }
      case "settings":
        if (pane === "settings" && active) return goTo(active);
        focusShell();
        return togglePane("settings");
    }
  };
  const handlers = useRef({ onShortcut, activate, goTo });
  useEffect(() => { handlers.current = { onShortcut, activate, goTo }; });

  // 通知が押されたら、そのカラムまでスクロールする（ウィンドウを前に出すのは Rust）
  useEffect(() => {
    let off: (() => void) | undefined;
    let disposed = false;
    void getBackend()
      .then((b) => Promise.all([b.listen("focus_column", (id) => handlers.current.goTo(id)), b.listen("confirm_open", (target) => setDialog((d) => ({ kind: "open", targets: [...(d?.kind === "open" ? d.targets.filter((t) => t.column !== target.column) : []), target] }))), b.listen("confirm_reload", (column) => { void b.focusShell(); setDialog({ kind: "reload", column }); }), b.listen("shortcut", (s) => handlers.current.onShortcut(s)), b.listen("column_focused", (id) => handlers.current.activate(id)), b.listen("launch_url", () => setLaunched(true))]))
      .then((all) => {
        const u = () => all.forEach((f) => f());
        if (disposed) return u();
        off = u;
        setLaunched(true); // 聞き始める前に渡されたもの
      });
    return () => {
      disposed = true;
      off?.();
    };
  }, []);

  // 1 つずつ開く。確かめているダイアログがあれば、閉じるまで待つ
  const ready = workspace !== null;
  useEffect(() => {
    if (!launched || !ready || dialog !== null) return;
    setLaunched(false);
    void (async () => {
      const r = await (await getBackend()).takeLaunchUrl();
      if (!r) return;
      openFound(r);
      setLaunched(true);
    })();
  }, [launched, ready, dialog, openFound]);

  const add = useCallback(async (choice: AddColumnChoice, { url, site: urlSite, set }: { url?: string; site?: SiteId; set?: string }) => {
    setDialog(null);
    const had = new Set(workspace?.columns.map((c) => c.id));
    // 途中で別のサイトを選び直したら、その URL は開かない
    const addColumn = async (profile: string) => {
      const added = nextWorkspace((w) => w.columns.some((c) => !had.has(c.id)));
      await apply(choice.site === "web" ? { type: "add_web_column", url: choice.address, profile, set } : { type: "add_column", site: choice.site, profile, set });
      const column = (await added).columns.find((c) => !had.has(c.id));
      if (column && url && choice.site === urlSite) open({ column: column.id, action: { type: "open", url } });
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
  const columns = workspace.columns.filter((c) => c.set === workspace.current_set);
  /** 選べるものがあるときだけ、登録済みから選ぶ画面を開ける */
  const reuse = (set: string = workspace.current_set) => (reusable(workspace, set).length > 0 ? () => setDialog({ kind: "reuse", set }) : undefined);
  const searchable = columns.filter((c) => canSearch(c.site));
  const postable = columns.filter((c) => canPost(c.site));
  const suspended = columns.filter((c) => statuses[c.id]?.lifecycle !== "live" && statuses[c.id] !== undefined).length;

  return (
    <div className="app">
      <Sidebar
        columns={columns}
        profiles={workspace.profiles}
        statuses={statuses}
        pane={pane}
        update={update}
        onJump={(id) => { activate(id); jump(id); }}
        onAdd={() => setDialog({ kind: "add" })}
        onSearch={searchable.length > 0 ? () => setDialog({ kind: "search" }) : undefined}
        onCompose={postable.length > 0 ? () => setDialog({ kind: "compose" }) : undefined}
        onOpenCopied={() => void openCopied()}
        onReadLater={() => togglePane("read_later")}
        onSettings={() => togglePane("settings")}
      />
      <div className="main">
        {pane === null && workspace.sets.length > 1 && <SetTabs sets={workspace.sets} current={workspace.current_set} columns={workspace.columns} statuses={statuses} onSwitch={switchSet} />}
        {pane === "settings" && <SettingsView workspace={workspace} statuses={statuses} update={update} onAddTo={(set) => (reuse(set) ?? (() => setDialog({ kind: "add", set })))()} onApply={(c) => void apply(c)} onUpdate={() => startUpdate(false)} onImport={() => void pickImport()} onClose={() => setPane(null)} />}
        {pane === "read_later" && <ReadLaterView posts={readLater} onOpen={(url) => void openLater(url)} onRemove={(url) => void getBackend().then((b) => b.removeReadLater(url))} onClose={() => setPane(null)} />}
        <Columns shell={shell} columns={columns} scroller={scroller} visible={pane === null && columns.length > 0} active={active} onActivate={activate} />
        {pane === null && columns.length === 0 && <EmptyState onPick={(site) => setDialog({ kind: "add", site })} onReuse={reuse()} />}
        {(pane !== null || columns.length === 0) && shell.globalNotice && (
          <footer className="bottom-bar"><span className="bottom-text" role="status">{shell.globalNotice}</span></footer>
        )}
        {pane === null && columns.length > 0 && (
          <BottomBar scroller={scroller} columnCount={columns.length} suspendedCount={suspended} notice={shell.globalNotice} />
        )}
      </div>
      {dialog?.kind === "add" && (
        <AddColumnDialog
          profiles={workspace.profiles} initialSite={dialog.site} onSubmit={(c) => void add(c, dialog)}
          onSupported={(site, url) => setDialog({ kind: "add", site, url, set: dialog.set })} onReuse={dialog.url ? undefined : reuse(dialog.set)} onClose={() => setDialog(null)}
        />
      )}
      {dialog?.kind === "reuse" && (
        <ReuseColumnsDialog
          workspace={workspace} statuses={statuses} set={dialog.set} onNew={() => setDialog({ kind: "add", set: dialog.set })} onClose={() => setDialog(null)}
          onSubmit={(cmds) => { setDialog(null); void (async () => { for (const c of cmds) await apply(c); })(); }}
        />
      )}
      {dialog?.kind === "choose" && (
        <ChooseColumnDialog reason={dialog.reason} columns={workspace.columns.filter((c) => dialog.columns.includes(c.id))} profiles={workspace.profiles} statuses={statuses} onPick={(id) => choose(id, dialog.url)} onClose={() => setDialog(null)} />
      )}
      {dialog?.kind === "search" && <SearchDialog columns={searchable} profiles={workspace.profiles} statuses={statuses} initial={searchChoice} onSubmit={search} onClose={() => setDialog(null)} />}
      {dialog?.kind === "compose" && <ComposeDialog columns={postable} profiles={workspace.profiles} statuses={statuses} initial={composing} onSubmit={compose} onClose={(state) => { setComposing(state); setDialog(null); }} />}
      {dialog?.kind === "open" && dialog.targets[0] && (
        <ConfirmDialog key={dialog.targets[0].column} title={tr("入力中の文章があります", "You have unsent text")} text={openText(workspace, dialog.targets[0].column)} action={tr("開く", "Open")} onConfirm={() => { open(dialog.targets[0]!); nextOpen(); }} onClose={nextOpen} />
      )}
      {dialog?.kind === "reload" && (
        <ConfirmDialog
          title={tr("入力中の文章があります", "You have unsent text")} text={tr("再読み込みすると消えます。", "Reloading will discard it.")} action={tr("再読み込み", "Reload")} onClose={() => { setDialog(null); goTo(dialog.column); }}
          onConfirm={() => { setDialog(null); goTo(dialog.column); void getBackend().then((b) => b.navigate(dialog.column, { type: "reload" })); }}
        />
      )}
      {dialog?.kind === "import" && (
        <ConfirmDialog
          title={tr("カラムと設定を入れ替えますか？", "Replace your columns and settings?")} text={importText(dialog.picked)} action={tr("入れ替える", "Replace")}
          onConfirm={() => void importFile(dialog.picked.file)} onClose={() => setDialog(null)}
        />
      )}
      {updateDialog?.type === "available" && updateDialog.ask && (
        <ConfirmDialog title={tr(`新しいバージョン ${updateDialog.version}`, `Version ${updateDialog.version} is available`)} text={tr("更新すると、アプリが再起動します。", "The app will restart to finish updating.")} action={tr("更新する", "Update")} later={{ label: tr("あとで", "Later"), onClick: postponeUpdate }} onConfirm={() => startUpdate(false)} onClose={() => setClosedUpdate(update)} />
      )}
      {updateDialog?.type === "draft" && (
        <ConfirmDialog title={tr("入力中の文章があります", "You have unsent text")} text={tr("更新すると消えます。", "Updating will discard it.")} action={tr("更新", "Update")} onConfirm={() => startUpdate(true)} onClose={() => setClosedUpdate(update)} />
      )}
      {updateDialog?.type === "failed" && (
        <ConfirmDialog title={tr("更新できませんでした", "Couldn’t update")} text={updateDialog.message} action={tr("再試行", "Try again")} onConfirm={() => startUpdate(false)} onClose={() => setClosedUpdate(update)} />
      )}
    </div>
  );
}
