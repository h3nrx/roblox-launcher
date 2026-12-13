import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Account,
  AccountUpdate,
  AppSettings,
  Group,
  InstallReport,
  LaunchBatch,
  LaunchRequest,
  LoginEvent,
  MultiInstanceStatus,
  Notice,
  ParsedTarget,
  PerformanceProfile,
  RobloxVersion,
  SessionAction,
  SessionInfo,
  VaultStatus,
} from "./types";

export class ApiError extends Error {
  constructor(
    public code: string,
    message: string,
  ) {
    super(message);
  }
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    const err = e as { code?: string; message?: string } | string;
    if (typeof err === "string") throw new ApiError("unknown", err);
    throw new ApiError(err.code ?? "unknown", err.message ?? "Unknown error");
  }
}

export const api = {
  // vault
  vaultStatus: () => call<VaultStatus>("vault_status"),
  vaultCreate: (password: string | null) => call<VaultStatus>("vault_create", { password }),
  vaultUnlock: (password: string | null) => call<VaultStatus>("vault_unlock", { password }),
  vaultLock: () => call<VaultStatus>("vault_lock"),
  vaultChangePassword: (current: string | null, newPassword: string | null) =>
    call<VaultStatus>("vault_change_password", { current, newPassword }),

  // accounts
  listAccounts: () => call<Account[]>("list_accounts"),
  accountAvatars: (userIds: number[]) => call<Record<string, string>>("account_avatars", { userIds }),
  beginLogin: () => call<string>("begin_login"),
  importCookie: (cookie: string) => call<Account>("import_cookie", { cookie }),
  updateAccount: (id: string, update: AccountUpdate) => call<Account>("update_account", { id, update }),
  setFavourite: (id: string, favourite: boolean) => call<void>("set_favourite", { id, favourite }),
  deleteAccount: (id: string) => call<void>("delete_account", { id }),
  validateAccounts: (ids: string[]) => call<Account[]>("validate_accounts", { ids }),

  // groups
  listGroups: () => call<Group[]>("list_groups"),
  createGroup: (name: string, color: string | null = null) =>
    call<Group>("create_group", { input: { name, color } }),
  updateGroup: (id: string, name: string, color: string | null = null) =>
    call<void>("update_group", { id, input: { name, color } }),
  deleteGroup: (id: string) => call<void>("delete_group", { id }),

  // profiles
  listProfiles: () => call<PerformanceProfile[]>("list_profiles"),
  saveProfile: (profile: PerformanceProfile) => call<PerformanceProfile>("save_profile", { profile }),
  deleteProfile: (id: string) => call<void>("delete_profile", { id }),

  // launching & sessions
  parseTarget: (input: string) => call<ParsedTarget>("parse_target", { input }),
  launch: (request: LaunchRequest) => call<LaunchBatch>("launch", { request }),
  cancelBatch: (batchId: string) => call<void>("cancel_batch", { batchId }),
  listSessions: () => call<SessionInfo[]>("list_sessions"),
  sessionAction: (id: string, action: SessionAction) => call<void>("session_action", { id, action }),

  // system
  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<AppSettings>("save_settings", { settings }),
  detectClients: () => call<InstallReport>("detect_clients"),
  latestRobloxVersion: () => call<RobloxVersion>("latest_roblox_version"),
  installRoblox: () => call<InstallReport>("install_roblox"),
  multiInstanceStatus: () => call<MultiInstanceStatus>("multi_instance_status"),
};

export const events = {
  onSessions: (cb: (s: SessionInfo[]) => void): Promise<UnlistenFn> =>
    listen<SessionInfo[]>("sessions://changed", (e) => cb(e.payload)),
  onNotice: (cb: (n: Notice) => void): Promise<UnlistenFn> =>
    listen<Notice>("app://notice", (e) => cb(e.payload)),
  onLogin: (cb: (e: LoginEvent) => void): Promise<UnlistenFn> =>
    listen<LoginEvent>("auth://login", (e) => cb(e.payload)),
};

export function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
