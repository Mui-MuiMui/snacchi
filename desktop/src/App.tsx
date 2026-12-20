import { useEffect, useState } from "react";
import type { Workspace } from "./bindings/Workspace";
import { EmptyState } from "./components/EmptyState";
import { Sidebar } from "./components/Sidebar";
import { getWorkspace } from "./ipc";

export function App() {
  const [workspace, setWorkspace] = useState<Workspace | null>(null);

  useEffect(() => {
    void getWorkspace().then(setWorkspace);
  }, []);

  return (
    <div className="app">
      <Sidebar columns={workspace?.columns ?? []} />
      <main className="columns" aria-label="カラム">
        {workspace !== null && workspace.columns.length === 0 && <EmptyState />}
      </main>
    </div>
  );
}
