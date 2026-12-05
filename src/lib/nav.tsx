import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

export type Page = "home" | "accounts" | "launch" | "monitor" | "settings";

interface Nav {
  page: Page;
  go: (page: Page, opts?: { accounts?: string[]; target?: string }) => void;
  /** Accounts/target pre-filled for the Launch page by another page. */
  preset: { accounts: string[]; target: string } | null;
  clearPreset: () => void;
}

const Ctx = createContext<Nav | null>(null);

export function useNav(): Nav {
  const n = useContext(Ctx);
  if (!n) throw new Error("useNav outside provider");
  return n;
}

export function NavProvider({ children }: { children: ReactNode }) {
  const [page, setPage] = useState<Page>("home");
  const [preset, setPreset] = useState<Nav["preset"]>(null);

  const go = useCallback<Nav["go"]>((next, opts) => {
    if (opts) setPreset({ accounts: opts.accounts ?? [], target: opts.target ?? "" });
    setPage(next);
  }, []);
  const clearPreset = useCallback(() => setPreset(null), []);

  const value = useMemo(() => ({ page, go, preset, clearPreset }), [page, go, preset, clearPreset]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
