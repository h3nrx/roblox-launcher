import { useCallback, useEffect, useRef, useState } from "react";
import { Activity, House, Lock, Rocket, Settings as SettingsIcon, Users } from "lucide-react";
import { api } from "./lib/api";
import { isLive } from "./lib/format";
import { NavProvider, useNav, type Page } from "./lib/nav";
import { StoreProvider, useStore } from "./lib/store";
import type { VaultStatus } from "./lib/types";
import { CommandPalette } from "./components/CommandPalette";
import { Titlebar } from "./components/Titlebar";
import { Spinner, Toasts } from "./components/ui";
import { Accounts } from "./pages/Accounts";
import { Home } from "./pages/Home";
import { Launch } from "./pages/Launch";
import { Monitor } from "./pages/Monitor";
import { Settings } from "./pages/Settings";
import { Unlock } from "./pages/Unlock";

export default function App() {
  const [vault, setVault] = useState<VaultStatus | null>(null);
  useEffect(() => {
    api.vaultStatus().then(setVault);
  }, []);

  if (!vault) return <div className="app" />;
  if (!vault.unlocked) {
    return (
      <div className="app">
        <Titlebar />
        <Unlock status={vault} onReady={setVault} />
      </div>
    );
  }
  return (
    <StoreProvider>
      <NavProvider>
        <Shell vault={vault} onVaultChange={setVault} />
      </NavProvider>
    </StoreProvider>
  );
}

const ORDER: Page[] = ["home", "accounts", "launch", "monitor", "settings"];

const PAGES: { id: Page; label: string; icon: typeof House }[] = [
  { id: "home", label: "Home", icon: House },
  { id: "accounts", label: "Accounts", icon: Users },
  { id: "launch", label: "Launch", icon: Rocket },
  { id: "monitor", label: "Monitor", icon: Activity },
];

function Shell({ vault, onVaultChange }: { vault: VaultStatus; onVaultChange: (s: VaultStatus) => void }) {
  const { page, go } = useNav();
  const { sessions } = useStore();
  const live = sessions.filter((s) => isLive(s.state));
  const pending = live.filter((s) => ["queued", "authenticating", "launching", "rejoining", "restarting"].includes(s.state));
  const running = live.filter((s) => s.pid).length;
  const label = page === "settings" ? "Settings" : PAGES.find((p) => p.id === page)?.label;
  const [palette, setPalette] = useState(false);
  // Pages further down the rail slide up into view, earlier ones slide down. The
  // direction is fixed per navigation so later re-renders don't restart the animation.
  const nav = useRef<{ page: Page; dir: "down" | "up" }>({ page, dir: "down" });
  if (nav.current.page !== page) {
    nav.current = { page, dir: ORDER.indexOf(page) >= ORDER.indexOf(nav.current.page) ? "down" : "up" };
  }
  const dir = nav.current.dir;
  const lock = useCallback(() => api.vaultLock().then(onVaultChange), [onVaultChange]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((o) => !o);
      } else if (/^[1-5]$/.test(e.key)) {
        e.preventDefault();
        setPalette(false);
        go(ORDER[Number(e.key) - 1]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);

  return (
    <div className="app">
      <Titlebar crumb={label}>
        {(running > 0 || pending.length > 0) && (
          <button className="activity enter" onClick={() => go("monitor")} data-tip="Open Monitor" data-tip-pos="bottom">
            {pending.length > 0 ? <Spinner /> : <span className="dot" style={{ background: "var(--ok)" }} />}
            {pending.length > 0 ? (
              <span>
                Launching <span className="num">{pending[0].accountLabel}</span>
                {pending.length > 1 && <span className="t-3"> +{pending.length - 1}</span>}
              </span>
            ) : (
              <span>
                <span className="num">{running}</span> running
              </span>
            )}
          </button>
        )}
      </Titlebar>

      <Rail page={page} go={go} hasLive={running > 0} onLock={lock} />

      <main className="content">
        <div key={page} className={`scroll page-enter from-${dir} ${page === "home" ? "locked" : ""}`} style={{ display: "flex", flexDirection: "column" }}>
          {page === "home" && <Home />}
          {page === "accounts" && <Accounts />}
          {page === "launch" && <Launch />}
          {page === "monitor" && <Monitor />}
          {page === "settings" && <Settings vault={vault} onVaultChange={onVaultChange} />}
        </div>
      </main>
      {palette && <CommandPalette onClose={() => setPalette(false)} onLock={lock} />}
      <Toasts />
    </div>
  );
}

function Rail({ page, go, hasLive, onLock }: { page: Page; go: (p: Page) => void; hasLive: boolean; onLock: () => void }) {
  const ref = useRef<HTMLElement>(null);
  // The indicator stretches across the gap first, then contracts onto the target.
  const [bar, setBar] = useState<{ top: number; height: number } | null>(null);
  useEffect(() => {
    const el = ref.current?.querySelector<HTMLElement>(".rail-btn.active");
    if (!el) return setBar(null);
    const top = el.offsetTop + el.offsetHeight / 2 - 10;
    setBar((cur) => (cur ? { top: Math.min(cur.top, top), height: Math.abs(cur.top - top) + 20 } : { top, height: 20 }));
    const t = setTimeout(() => setBar({ top, height: 20 }), 170);
    return () => clearTimeout(t);
  }, [page]);

  const btn = (id: Page, label: string, Icon: typeof House) => (
    <button key={id} className={`rail-btn ${page === id ? "active" : ""}`} data-tip={label} aria-label={label} onClick={() => go(id)}>
      <Icon size={18} strokeWidth={1.75} />
      {id === "monitor" && hasLive && <span className="dot" />}
    </button>
  );

  return (
    <nav className="rail" ref={ref}>
      {bar && <span className="rail-indicator" style={{ transform: `translateY(${bar.top}px)`, height: bar.height }} />}
      {PAGES.map((p) => btn(p.id, p.label, p.icon))}
      <div className="grow" />
      <button className="rail-btn" data-tip="Lock vault" aria-label="Lock vault" onClick={onLock}>
        <Lock size={17} strokeWidth={1.75} />
      </button>
      {btn("settings", "Settings", SettingsIcon)}
    </nav>
  );
}
