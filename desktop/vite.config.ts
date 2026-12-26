import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // Rust のビルド結果（src-tauri/target）を監視しない。監視すると、ビルド中の DLL を開こうとして落ちる
  server: { port: 1420, strictPort: true, fs: { allow: [".."] }, watch: { ignored: ["**/src-tauri/**"] } },
});
