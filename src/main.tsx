import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import App from "./App";
import { installSpotlight } from "./lib/spotlight";
import { applyTheme, loadTheme } from "./lib/theme";
import "./styles/app.css";

async function boot() {
  if (import.meta.env.DEV && !isTauri()) {
    const { installMocks } = await import("./lib/mock");
    installMocks();
  }
  applyTheme(loadTheme());
  installSpotlight();
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}

boot();
