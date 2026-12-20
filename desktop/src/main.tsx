import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles.css";
import { installTokens } from "./theme";

installTokens();

async function root() {
  // 開発時だけ使う状態の一覧。本番のビルドには入らない
  if (import.meta.env.DEV && new URLSearchParams(location.search).get("gallery") === "states") {
    const { StatesGallery } = await import("./dev/StatesGallery");
    return <StatesGallery />;
  }
  return <App />;
}

void root().then((el) => createRoot(document.getElementById("root")!).render(<StrictMode>{el}</StrictMode>));
