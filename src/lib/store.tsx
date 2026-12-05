import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, errorMessage, events } from "./api";
import type { Account, AppSettings, Group, Notice, PerformanceProfile, SessionInfo } from "./types";

export interface Toast extends Notice {
  id: number;
  leaving?: boolean;
}

/** Recent samples for sparklines: per-session CPU, plus totals across all clients. */
export interface History {
  sessions: Record<string, number[]>;
  cpu: number[];
  ram: number[];
}

const SAMPLES = 40;
const push = (arr: number[] | undefined, v: number) => [...(arr ?? []), v].slice(-SAMPLES);

interface Store {
  accounts: Account[];
  groups: Group[];
  profiles: PerformanceProfile[];
  sessions: SessionInfo[];
  history: History;
  settings: AppSettings | null;
  avatars: Record<string, string>;
  toasts: Toast[];
  reloadAccounts: () => Promise<void>;
  reloadGroups: () => Promise<void>;
  reloadProfiles: () => Promise<void>;
  setSettings: (s: AppSettings) => void;
  toast: (level: Notice["level"], message: string) => void;
  dismissToast: (id: number) => void;
  /** Runs an async action, reporting failures as an error toast. */
  run: <T>(fn: () => Promise<T>) => Promise<T | undefined>;
}

const Ctx = createContext<Store | null>(null);

export function useStore(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("useStore outside provider");
  return s;
}

export function StoreProvider({ children }: { children: ReactNode }) {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [profiles, setProfiles] = useState<PerformanceProfile[]>([]);
  const [sessions, setSessions] = useState<SessionInfo[]>([]);
  const [history, setHistory] = useState<History>({ sessions: {}, cpu: [], ram: [] });
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [avatars, setAvatars] = useState<Record<string, string>>({});
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextId = useRef(1);

  const dismissToast = useCallback((id: number) => {
    setToasts((t) => t.map((x) => (x.id === id ? { ...x, leaving: true } : x)));
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 200);
  }, []);
  const toast = useCallback(
    (level: Notice["level"], message: string) => {
      const id = nextId.current++;
      setToasts((t) => [...t.slice(-4), { id, level, message }]);
      setTimeout(() => dismissToast(id), level === "error" ? 9000 : 6000);
    },
    [dismissToast],
  );
  const run = useCallback(
    async <T,>(fn: () => Promise<T>) => {
      try {
        return await fn();
      } catch (e) {
        toast("error", errorMessage(e));
        return undefined;
      }
    },
    [toast],
  );

  const reloadAccounts = useCallback(async () => {
    const list = await api.listAccounts();
    setAccounts(list);
    const missing = list.map((a) => a.userId).filter((id) => !(String(id) in avatars));
    if (missing.length) {
      api
        .accountAvatars(missing)
        .then((m) => setAvatars((prev) => ({ ...prev, ...m })))
        .catch(() => undefined);
    }
  }, [avatars]);
  const ingest = useCallback((list: SessionInfo[]) => {
    setSessions(list);
    setHistory((h) => {
      const next: Record<string, number[]> = {};
      let cpu = 0;
      let ram = 0;
      for (const s of list) {
        if (!s.stats) continue;
        cpu += s.stats.cpuPercent;
        ram += s.stats.workingSetBytes;
        next[s.id] = push(h.sessions[s.id], s.stats.cpuPercent);
      }
      return { sessions: next, cpu: push(h.cpu, cpu), ram: push(h.ram, ram) };
    });
  }, []);

  const reloadGroups = useCallback(async () => setGroups(await api.listGroups()), []);
  const reloadProfiles = useCallback(async () => setProfiles(await api.listProfiles()), []);

  useEffect(() => {
    run(async () => {
      await Promise.all([reloadAccounts(), reloadGroups(), reloadProfiles()]);
      setSettings(await api.getSettings());
      ingest(await api.listSessions());
    });
    const subs = [
      events.onSessions(ingest),
      events.onNotice((n) => toast(n.level, n.message)),
      events.onLogin((e) => {
        if (e.status === "success") {
          toast("info", `Signed in as ${e.account.username}`);
          reloadAccounts();
        } else if (e.status === "error") {
          toast("error", e.message);
        }
      }),
    ];
    return () => subs.forEach((p) => p.then((un) => un()));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const value = useMemo<Store>(
    () => ({
      accounts,
      groups,
      profiles,
      sessions,
      history,
      settings,
      avatars,
      toasts,
      reloadAccounts,
      reloadGroups,
      reloadProfiles,
      setSettings,
      toast,
      dismissToast,
      run,
    }),
    [accounts, groups, profiles, sessions, history, settings, avatars, toasts, reloadAccounts, reloadGroups, reloadProfiles, toast, dismissToast, run],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
