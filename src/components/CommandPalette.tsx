import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Activity, CornerDownLeft, House, Lock, Palette, Play, Power, Rocket, Search, Settings, Users } from "lucide-react";
import { api } from "../lib/api";
import { isLive } from "../lib/format";
import { useNav, type Page } from "../lib/nav";
import { useStore } from "../lib/store";
import { applyTheme, THEMES } from "../lib/theme";
import { Avatar, useExit } from "./ui";

interface Command {
  id: string;
  group: string;
  label: string;
  hint?: string;
  keywords?: string;
  icon: ReactNode;
  run: () => void;
}

const PAGES: { id: Page; label: string; icon: ReactNode }[] = [
  { id: "home", label: "Home", icon: <House size={14} /> },
  { id: "accounts", label: "Accounts", icon: <Users size={14} /> },
  { id: "launch", label: "Launch", icon: <Rocket size={14} /> },
  { id: "monitor", label: "Monitor", icon: <Activity size={14} /> },
  { id: "settings", label: "Settings", icon: <Settings size={14} /> },
];

export function CommandPalette({ onClose, onLock }: { onClose: () => void; onLock: () => void }) {
  const { accounts, sessions, run } = useStore();
  const { go } = useNav();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const [leaving, exit] = useExit();
  const close = () => exit(onClose);

  const commands = useMemo<Command[]>(() => {
    const live = sessions.filter((s) => isLive(s.state));
    const running = new Set(live.map((s) => s.accountId));
    return [
      ...PAGES.map((p, i) => ({
        id: `page:${p.id}`,
        group: "Go to",
        label: p.label,
        hint: `Ctrl ${i + 1}`,
        icon: p.icon,
        run: () => go(p.id),
      })),
      ...accounts
        .filter((a) => a.cookieValid && !running.has(a.id))
        .map((a) => ({
          id: `acc:${a.id}`,
          group: "Launch account",
          label: a.alias || a.displayName,
          hint: `@${a.username}`,
          keywords: `${a.username} ${a.userId} launch play`,
          icon: <Avatar userId={a.userId} name={a.username} size={26} />,
          run: () => go("launch", { accounts: [a.id] }),
        })),
      ...(live.length
        ? [
            {
              id: "close-all",
              group: "Actions",
              label: `Close all clients (${live.length})`,
              keywords: "stop kill quit",
              icon: <Power size={14} />,
              run: () => live.forEach((s) => run(() => api.sessionAction(s.id, s.pid ? "close" : "cancel"))),
            },
          ]
        : []),
      {
        id: "lock",
        group: "Actions",
        label: "Lock vault",
        keywords: "security password",
        icon: <Lock size={14} />,
        run: onLock,
      },
      ...THEMES.map((t) => ({
        id: `theme:${t.id}`,
        group: "Actions",
        label: `Theme: ${t.label}`,
        keywords: "appearance color dark",
        icon: <Palette size={14} />,
        run: () => applyTheme(t.id),
      })),
    ];
  }, [accounts, sessions, go, run, onLock]);

  const results = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return commands;
    return commands.filter((c) => {
      const hay = `${c.label} ${c.hint ?? ""} ${c.keywords ?? ""} ${c.group}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  }, [commands, query]);

  useEffect(() => setActive(0), [query]);
  useEffect(() => {
    listRef.current?.querySelector(".cmdk-item.active")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const exec = (c: Command | undefined) => {
    if (!c) return;
    c.run();
    close();
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setActive((i) => (results.length ? (i + 1) % results.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((i) => (results.length ? (i - 1 + results.length) % results.length : 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      exec(results[active]);
    } else if (e.key === "Escape") {
      close();
    }
  };

  let lastGroup = "";
  return (
    <div className={`cmdk-backdrop ${leaving ? "leaving" : ""}`} onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div className="cmdk" role="dialog" aria-label="Command palette" onKeyDown={onKey}>
        <label className="cmdk-input">
          <Search size={17} />
          <input autoFocus placeholder="Search pages, accounts and actions…" value={query} onChange={(e) => setQuery(e.target.value)} spellCheck={false} />
          <kbd>Esc</kbd>
        </label>
        <div className="cmdk-list" ref={listRef}>
          {results.length === 0 && <div className="cmdk-empty">No results for “{query}”</div>}
          {results.map((c, i) => {
            const header = c.group !== lastGroup ? <div className="cmdk-group">{c.group}</div> : null;
            lastGroup = c.group;
            return (
              <div key={c.id}>
                {header}
                <button className={`cmdk-item ${i === active ? "active" : ""}`} onMouseMove={() => setActive(i)} onClick={() => exec(c)}>
                  {c.group === "Launch account" ? c.icon : <span className="ico">{c.icon}</span>}
                  <span className="truncate">{c.label}</span>
                  {c.hint && <span className="hint">{c.hint}</span>}
                  {c.group === "Launch account" && i === active && <Play size={12} fill="currentColor" />}
                </button>
              </div>
            );
          })}
        </div>
        <div className="cmdk-foot">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> to move
          </span>
          <span>
            <kbd>
              <CornerDownLeft size={10} />
            </kbd>{" "}
            to select
          </span>
        </div>
      </div>
    </div>
  );
}
