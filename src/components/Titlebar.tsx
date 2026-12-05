import { useEffect, useMemo, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronRight, Copy, Minus, Square, X } from "lucide-react";
import { Logo } from "./ui";

export function Titlebar({ crumb, children }: { crumb?: string; children?: ReactNode }) {
  const win = useMemo(() => getCurrentWindow(), []);
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    win.isMaximized().then(setMaximized).catch(() => undefined);
    const un = win.onResized(() => win.isMaximized().then(setMaximized).catch(() => undefined));
    return () => {
      un.then((f) => f()).catch(() => undefined);
    };
  }, [win]);

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="brand" data-tauri-drag-region>
        <Logo />
        Roblox Launcher
      </div>
      {crumb && (
        <div className="crumbs" data-tauri-drag-region>
          <ChevronRight size={13} />
          <span className="current">{crumb}</span>
        </div>
      )}
      <div className="titlebar-drag" data-tauri-drag-region />
      <div className="titlebar-tools">
        {children}
      </div>
      <div className="win-controls">
        <button className="win-btn" aria-label="Minimise" onClick={() => win.minimize()}>
          <Minus size={15} strokeWidth={1.5} />
        </button>
        <button className="win-btn" aria-label={maximized ? "Restore" : "Maximise"} onClick={() => win.toggleMaximize()}>
          {maximized ? <Copy size={12} strokeWidth={1.5} style={{ transform: "scaleX(-1)" }} /> : <Square size={12} strokeWidth={1.5} />}
        </button>
        <button className="win-btn close" aria-label="Close" onClick={() => win.close()}>
          <X size={16} strokeWidth={1.5} />
        </button>
      </div>
    </header>
  );
}
