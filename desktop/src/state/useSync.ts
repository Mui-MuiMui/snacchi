import { useEffect, useState } from "react";
import type { SyncState } from "../bindings/SyncState";
import { getBackend } from "../ipc";

/** スマホとの同期の状態。届くまでは null */
export function useSync(): SyncState | null {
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
    };
  }, []);
  return sync;
}
