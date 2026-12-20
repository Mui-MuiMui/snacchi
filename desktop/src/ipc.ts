import { invoke } from "@tauri-apps/api/core";
import type { Workspace } from "./bindings/Workspace";

export function getWorkspace(): Promise<Workspace> {
  return invoke<Workspace>("get_workspace");
}
