// Mirrors of the Rust DTOs (serde camelCase).

export interface VaultStatus {
  exists: boolean;
  unlocked: boolean;
  passwordProtected: boolean;
}

export interface Account {
  id: string;
  userId: number;
  username: string;
  displayName: string;
  alias: string | null;
  notes: string;
  favourite: boolean;
  groupId: string | null;
  profileId: string | null;
  cookieValid: boolean;
  lastValidatedAt: number | null;
  lastLaunchedAt: number | null;
  createdAt: number;
  updatedAt: number;
}

export interface AccountUpdate {
  alias: string | null;
  notes: string;
  favourite: boolean;
  groupId: string | null;
  profileId: string | null;
}

export interface Group {
  id: string;
  name: string;
  color: string | null;
  sortOrder: number;
}

export type Priority = "idle" | "belowNormal" | "normal" | "aboveNormal" | "high";
export type Renderer = "d3d11" | "vulkan" | "openGl";

export interface ResourceLimits {
  cpuRatePercent: number | null;
  workingSetMb: number | null;
  priority: Priority | null;
  affinityMask: number | null;
}

export interface PerformanceProfile {
  id: string;
  name: string;
  fpsCap: number | null;
  graphicsQuality: number | null;
  renderer: Renderer | null;
  fflags: Record<string, string | number | boolean>;
  limits: ResourceLimits;
}

export type JoinTarget =
  | { kind: "place"; placeId: number }
  | { kind: "server"; placeId: number; jobId: string }
  | { kind: "privateServer"; placeId: number; linkCode: string }
  | { kind: "shareLink"; code: string }
  | { kind: "followUser"; userId: number };

export interface ParsedTarget {
  target: JoinTarget;
  label: string;
}

export type LaunchStrategy =
  | { mode: "sequential"; delayMs: number; waitForJoin: boolean }
  | { mode: "parallel"; maxConcurrent: number; staggerMs: number };

export interface SessionPolicy {
  autoRejoin: boolean;
  restartOnCrash: boolean;
}

export interface LaunchRequest {
  accountIds: string[];
  target: string;
  profileId: string | null;
  strategy: LaunchStrategy;
  policy: SessionPolicy;
}

export interface LaunchBatch {
  batchId: string;
  sessionIds: string[];
  skipped: string[];
}

export type SessionState =
  | "queued"
  | "authenticating"
  | "launching"
  | "running"
  | "inGame"
  | "disconnected"
  | "rejoining"
  | "restarting"
  | "exited"
  | "crashed"
  | "failed"
  | "cancelled";

export interface ProcStats {
  cpuPercent: number;
  workingSetBytes: number;
  privateBytes: number;
}

export interface SessionInfo {
  id: string;
  batchId: string;
  accountId: string;
  accountLabel: string;
  target: JoinTarget;
  targetLabel: string;
  profileName: string | null;
  policy: SessionPolicy;
  state: SessionState;
  pid: number | null;
  startedAt: number | null;
  jobId: string | null;
  restarts: number;
  rejoins: number;
  lastError: string | null;
  warnings: string[];
  stats: ProcStats | null;
}

export type SessionAction =
  | "focus"
  | "minimize"
  | "restore"
  | "close"
  | "kill"
  | "trimMemory"
  | "rejoin"
  | "cancel"
  | "dismiss";

export type LaunchMode = "direct" | "protocol";

export interface AppSettings {
  launchMode: LaunchMode;
  clientPath: string | null;
  multiInstance: boolean;
  singletonNames: string[];
  defaultProfileId: string | null;
  labelWindows: boolean;
  settleMs: number;
  protocolTimeoutMs: number;
  joinTimeoutMs: number;
  rejoinDelayMs: number;
  rejoinGraceMs: number;
  rejoinMaxAttempts: number;
  rejoinWindowSecs: number;
  rejoinSameServer: boolean;
  restartDelayMs: number;
  restartMax: number;
  closeClientsOnExit: boolean;
}

export type InstallKind = "official" | "bloxstrap" | "fishstrap" | "voidstrap" | "custom" | "unknown";

export interface ClientInstall {
  kind: InstallKind;
  exe: string;
  versionDir: string;
  version: string;
  modifiedMs: number;
}

export interface InstallReport {
  installs: ClientInstall[];
  protocolHandler: { command: string; exe: string | null; kind: InstallKind } | null;
  directChoice: ClientInstall | null;
}

export interface RobloxVersion {
  version: string;
  clientVersionUpload: string;
}

export interface MutexStatus {
  name: string;
  state: "owned" | "heldByOther" | "unavailable";
  reason?: string;
}

export interface MultiInstanceStatus {
  enabled: boolean;
  active: boolean;
  mutexes: MutexStatus[];
}

export interface Notice {
  level: "info" | "warning" | "error";
  message: string;
}

export type LoginEvent =
  | { status: "success"; loginId: string; account: Account }
  | { status: "cancelled"; loginId: string }
  | { status: "error"; loginId: string; message: string };
