// Dev-only fake backend so the UI can be previewed in a normal browser (`npm run dev`).
// Loaded from main.tsx only when running outside Tauri in development; never bundled
// into production builds.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { Account, AppSettings, Group, PerformanceProfile, SessionInfo, SessionState, VaultStatus } from "./types";

const now = Date.now();
let officialVersion = "version-0000000000000001";
const latestOfficial = { version: "0.750.0.7502041", clientVersionUpload: "version-0000000000000002" };
const min = 60_000;

let vault: VaultStatus = { exists: true, unlocked: false, passwordProtected: true };

const groups: Group[] = [
  { id: "g-main", name: "Main", color: "#7aa2ff", sortOrder: 0 },
  { id: "g-farm", name: "Farm", color: "#4ade80", sortOrder: 1 },
  { id: "g-trade", name: "Trade", color: "#f5b544", sortOrder: 2 },
];

const mk = (i: number, username: string, display: string, extra: Partial<Account> = {}): Account => ({
  id: `a${i}`,
  userId: 1000 + i,
  username,
  displayName: display,
  alias: null,
  notes: "",
  favourite: false,
  groupId: null,
  profileId: null,
  cookieValid: true,
  lastValidatedAt: now - 3 * min,
  lastLaunchedAt: now - i * 47 * min,
  createdAt: now - 30 * 24 * 60 * min,
  updatedAt: now - min,
  ...extra,
});

let accounts: Account[] = [
  mk(1, "nova_builds", "Nova", { alias: "Main", favourite: true, groupId: "g-main", notes: "Primary account. Keep out of batches." }),
  mk(2, "nova_alt01", "Alt 01", { groupId: "g-farm", favourite: true }),
  mk(3, "nova_alt02", "Alt 02", { groupId: "g-farm", favourite: true }),
  mk(4, "quietmarket", "Trader", { groupId: "g-trade" }),
  mk(5, "afk_unit_1", "AFK 1", { groupId: "g-farm" }),
  mk(6, "afk_unit_2", "AFK 2", { groupId: "g-farm", cookieValid: false }),
  mk(7, "studio_nova", "Builder", { lastLaunchedAt: null }),
];

let profiles: PerformanceProfile[] = [
  {
    id: "p-farm",
    name: "Background farm",
    fpsCap: 15,
    graphicsQuality: 1,
    renderer: "d3d11",
    fflags: {},
    limits: { cpuRatePercent: 8, workingSetMb: 900, priority: "belowNormal", affinityMask: null },
  },
  {
    id: "p-play",
    name: "Play",
    fpsCap: 240,
    graphicsQuality: null,
    renderer: null,
    fflags: {},
    limits: { cpuRatePercent: null, workingSetMb: null, priority: "aboveNormal", affinityMask: null },
  },
];

let settings: AppSettings = {
  launchMode: "direct",
  clientPath: null,
  multiInstance: true,
  singletonNames: ["ROBLOX_singletonMutex", "ROBLOX_singletonEvent"],
  defaultProfileId: "p-farm",
  labelWindows: true,
  settleMs: 6000,
  protocolTimeoutMs: 180000,
  joinTimeoutMs: 90000,
  rejoinDelayMs: 5000,
  rejoinGraceMs: 12000,
  rejoinMaxAttempts: 5,
  rejoinWindowSecs: 600,
  rejoinSameServer: true,
  restartDelayMs: 5000,
  restartMax: 3,
  closeClientsOnExit: false,
};

const session = (acc: Account, state: SessionState, extra: Partial<SessionInfo> = {}): SessionInfo => ({
  id: `s-${acc.id}`,
  batchId: "b1",
  accountId: acc.id,
  accountLabel: acc.alias ?? acc.displayName,
  target: { kind: "place", placeId: 4410028153 },
  targetLabel: "Sky Islands",
  profileName: "Background farm",
  policy: { autoRejoin: true, restartOnCrash: true },
  state,
  pid: 18000 + Number(acc.id.slice(1)) * 37,
  startedAt: now - Number(acc.id.slice(1)) * 13 * min,
  jobId: "8f3a1c2e-0d4b-4a11-9c55-2b7e0f9a6d11",
  restarts: 0,
  rejoins: 0,
  lastError: null,
  warnings: [],
  stats: { cpuPercent: 4, workingSetBytes: 700 * 1024 ** 2, privateBytes: 900 * 1024 ** 2 },
  ...extra,
});

let sessions: SessionInfo[] = [
  session(accounts[1], "inGame"),
  session(accounts[2], "inGame", { rejoins: 2 }),
  session(accounts[4], "disconnected", { lastError: "Disconnected (277)" }),
  session(accounts[3], "launching", { pid: null, startedAt: null, stats: null, jobId: null, targetLabel: "Place 920587237", profileName: null }),
  session(accounts[6], "crashed", { pid: null, stats: null, lastError: "Client exited with code 0xc0000005", targetLabel: "Place 1818" }),
];

function jitter() {
  sessions = sessions.map((s) =>
    s.stats && s.pid
      ? {
          ...s,
          stats: {
            ...s.stats,
            cpuPercent: Math.max(0.4, Math.min(30, s.stats.cpuPercent + (Math.random() - 0.5) * 3)),
            workingSetBytes: Math.max(300e6, s.stats.workingSetBytes + (Math.random() - 0.5) * 20e6),
          },
        }
      : s,
  );
  emit("sessions://changed", sessions);
}

const placeholderAvatar = (seed: number) =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="hsl(${(seed * 47) % 360} 18% 20%)"/><rect x="20" y="14" width="24" height="22" rx="4" fill="hsl(${(seed * 47) % 360} 30% 62%)"/><rect x="14" y="40" width="36" height="24" rx="6" fill="hsl(${(seed * 91) % 360} 40% 45%)"/><circle cx="27" cy="24" r="2" fill="#111"/><circle cx="37" cy="24" r="2" fill="#111"/></svg>`,
  )}`;

type Args = Record<string, any>;

const handlers: Record<string, (a: Args) => unknown> = {
  vault_status: () => vault,
  vault_unlock: () => (vault = { ...vault, unlocked: true }),
  vault_create: (a) => (vault = { exists: true, unlocked: true, passwordProtected: !!a.password }),
  vault_lock: () => (vault = { ...vault, unlocked: false }),
  vault_change_password: (a) => (vault = { ...vault, passwordProtected: !!a.newPassword }),
  list_accounts: () => accounts,
  account_avatars: (a) => Object.fromEntries((a.userIds as number[]).map((id) => [id, placeholderAvatar(id)])),
  begin_login: () => "login-1",
  import_cookie: () => {
    throw { code: "invalid", message: "That doesn't look like a .ROBLOSECURITY cookie" };
  },
  update_account: (a) => {
    accounts = accounts.map((x) => (x.id === a.id ? { ...x, ...a.update } : x));
    return accounts.find((x) => x.id === a.id);
  },
  set_favourite: (a) => {
    accounts = accounts.map((x) => (x.id === a.id ? { ...x, favourite: a.favourite } : x));
  },
  delete_account: (a) => {
    accounts = accounts.filter((x) => x.id !== a.id);
  },
  validate_accounts: () => accounts,
  list_groups: () => groups,
  create_group: (a) => {
    const g = { id: `g${groups.length + 1}`, name: a.input.name, color: null, sortOrder: groups.length };
    groups.push(g);
    return g;
  },
  update_group: () => undefined,
  delete_group: () => undefined,
  list_profiles: () => profiles,
  save_profile: (a) => {
    const p = { ...a.profile, id: a.profile.id || `p${profiles.length + 1}` };
    profiles = [...profiles.filter((x) => x.id !== p.id), p];
    return p;
  },
  delete_profile: (a) => {
    profiles = profiles.filter((p) => p.id !== a.id);
  },
  parse_target: (a) => {
    const s = String(a.input).trim();
    const m = s.match(/(\d{3,})/);
    if (!m) throw { code: "invalid", message: "Enter a place ID or a game link" };
    return { target: { kind: "place", placeId: Number(m[1]) }, label: `Place ${m[1]}` };
  },
  launch: (a) => {
    const ids = a.request.accountIds as string[];
    const add = accounts
      .filter((x) => ids.includes(x.id))
      .map((acc) => session(acc, "queued", { id: `s-${acc.id}-${Date.now()}`, pid: null, stats: null, startedAt: null, jobId: null }));
    sessions = [...sessions, ...add];
    add.forEach((s, i) =>
      setTimeout(() => {
        sessions = sessions.map((x) =>
          x.id === s.id ? { ...x, state: "inGame", pid: 20000 + i, startedAt: Date.now(), stats: { cpuPercent: 6, workingSetBytes: 650e6, privateBytes: 800e6 } } : x,
        );
      }, 1500 + i * 1200),
    );
    return { batchId: "b2", sessionIds: add.map((s) => s.id), skipped: [] };
  },
  cancel_batch: () => undefined,
  list_sessions: () => sessions,
  session_action: (a) => {
    if (a.action === "dismiss") sessions = sessions.filter((s) => s.id !== a.id);
    if (a.action === "kill" || a.action === "close")
      sessions = sessions.map((s) => (s.id === a.id ? { ...s, state: "exited", pid: null, stats: null } : s));
  },
  get_settings: () => settings,
  save_settings: (a) => (settings = a.settings),
  detect_clients: () => ({
    installs: [
      { kind: "bloxstrap", exe: "C:\\Users\\you\\AppData\\Local\\Bloxstrap\\Versions\\version-7a2c\\RobloxPlayerBeta.exe", versionDir: "", version: "version-7a2c", modifiedMs: now },
      { kind: "official", exe: `C:\\Users\\you\\AppData\\Local\\Roblox\\Versions\\${officialVersion}\\RobloxPlayerBeta.exe`, versionDir: "", version: officialVersion, modifiedMs: now - min },
    ],
    protocolHandler: { command: "Bloxstrap.exe -player %1", exe: null, kind: "bloxstrap" },
    directChoice: { kind: "bloxstrap", exe: "", versionDir: "", version: "version-7a2c", modifiedMs: now },
  }),
  latest_roblox_version: () => latestOfficial,
  install_roblox: () => {
    officialVersion = latestOfficial.clientVersionUpload;
    return handlers.detect_clients({});
  },
  multi_instance_status: () => ({
    enabled: settings.multiInstance,
    active: true,
    mutexes: [
      { name: "ROBLOX_singletonMutex", state: "owned" },
      { name: "ROBLOX_singletonEvent", state: "unavailable", reason: "name in use by another object type" },
    ],
  }),
};

export function installMocks() {
  mockWindows("main");
  mockIPC(
    async (cmd, args) => {
      const h = handlers[cmd];
      if (!h) return undefined;
      await new Promise((r) => setTimeout(r, 120));
      return h((args ?? {}) as Args);
    },
    { shouldMockEvents: true },
  );
  setInterval(jitter, 2000);
}
