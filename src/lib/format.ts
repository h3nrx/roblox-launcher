import type { SessionState } from "./types";

export function bytes(n: number | undefined | null): string {
  if (!n) return "—";
  const units = ["B", "KB", "MB", "GB"];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(i >= 2 ? 1 : 0)} ${units[i]}`;
}

export function duration(fromMs: number | null, now = Date.now()): string {
  if (!fromMs) return "—";
  const s = Math.max(0, Math.floor((now - fromMs) / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (h) return `${h}h ${m}m`;
  if (m) return `${m}m ${s % 60}s`;
  return `${s}s`;
}

export function relative(ms: number | null): string {
  if (!ms) return "never";
  const diff = Date.now() - ms;
  const mins = Math.round(diff / 60000);
  if (mins < 1) return "just now";
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  if (hours < 48) return `${hours} h ago`;
  return new Date(ms).toLocaleDateString();
}

export const STATE_LABEL: Record<SessionState, string> = {
  queued: "Queued",
  authenticating: "Signing in",
  launching: "Launching",
  running: "Running",
  inGame: "In game",
  disconnected: "Disconnected",
  rejoining: "Rejoining",
  restarting: "Restarting",
  exited: "Closed",
  crashed: "Crashed",
  failed: "Failed",
  cancelled: "Cancelled",
};

export type Tone = "ok" | "busy" | "warn" | "bad" | "idle";

export const STATE_TONE: Record<SessionState, Tone> = {
  queued: "idle",
  authenticating: "busy",
  launching: "busy",
  running: "ok",
  inGame: "ok",
  disconnected: "warn",
  rejoining: "busy",
  restarting: "busy",
  exited: "idle",
  crashed: "bad",
  failed: "bad",
  cancelled: "idle",
};

export function isLive(state: SessionState): boolean {
  return !["exited", "crashed", "failed", "cancelled"].includes(state);
}
