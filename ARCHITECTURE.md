# Roblox Launcher — Architecture

Windows desktop app for managing Roblox accounts and running several independent
Roblox client processes side by side. Tauri 2 (Rust) backend, React 19 + TypeScript UI.

## Guiding rules

| Rule | How it is enforced |
| --- | --- |
| Never patch or inject into Roblox | Clients are started as ordinary processes. Multi-instance works by **holding** Roblox's named singleton mutex from our own process; no Roblox file or memory is modified. |
| Performance tweaks are temporary | FastFlags are written to the client's `ClientSettings/ClientAppSettings.json` only for the lifetime of the processes that use them. The original file is backed up (in memory and on disk) and restored when the last client using that folder exits, when the app quits, or on next start after a crash. CPU/RAM/priority limits use Job Objects and process APIs that die with the process. |
| Secrets stay local and encrypted | `.ROBLOSECURITY` cookies live only in a SQLCipher database. Its 256‑bit key is wrapped with DPAPI (current Windows user) and optionally with Argon2id(master password) + XChaCha20‑Poly1305. Cookies are never returned to the UI and are only ever sent to `*.roblox.com` endpoints in request headers. |
| Works with official client and bootstrappers | Two launch routes: **Direct** (spawn `RobloxPlayerBeta.exe` from any detected install: official, Bloxstrap, Fishstrap, Voidstrap or a custom path) and **Protocol** (hand a `roblox-player:` URI to whatever handler is registered, so the bootstrapper does its own thing). |

## Process model

```
            ┌────────────────────────── Roblox-Launcher.exe ───────────────────────────┐
 React UI ──┤ commands ─► Engine ──► spawn lock ──► auth ticket ─► spawn client │
 (webview)  │               │            │                                       │
            │               │            └─► FlagOverlay (temp ClientAppSettings)│
            │               │                                                    │
            │               ├─► Supervisor tick (1 s): exit codes, CPU/RAM,      │
            │               │     log tail → join/disconnect, rejoin/restart     │
            │               └─► SingletonHolder thread (owns ROBLOX_singleton*)  │
            └──────────────────────────────┬─────────────────────────────────────┘
                                           │ one handle + optional Job Object each
              RobloxPlayerBeta.exe  RobloxPlayerBeta.exe  RobloxPlayerBeta.exe …
              (account A, ticket A) (account B, ticket B) (account C, ticket C)
```

**Isolation.** Every client gets its own single-use authentication ticket minted
from its own account cookie, so each process holds exactly one session. Cookies are
attached per request (no shared cookie jar), so accounts can't leak into each other.

**Attribution.** The critical section (write flags → mint ticket → spawn → identify
PID → wait for the client to read its flags) runs under one async lock. That makes
"which PID / which log file belongs to which account" unambiguous, even when launching
in parallel. Everything outside that section (waiting for clients to join) overlaps.

**Launch strategies.**
- *Sequential*: one account at a time, optionally waiting until it has joined a server, then a configurable delay.
- *Parallel*: up to N clients loading at once, with a minimum gap between spawns.

**Supervision.** Each session keeps a process handle (immune to PID reuse). The supervisor
polls exit state, samples CPU/RAM via `GetProcessTimes`/`GetProcessMemoryInfo`, and tails
the client's own log file for join, teleport, leave and disconnect markers.
- Disconnect that isn't a teleport or deliberate leave and isn't followed by a rejoin within the grace period → kill, then rejoin (the same server if possible). Rate-limited per session.
- Non-zero exit → optional restart with a cap.

## Folder structure

```
src-tauri/
  src/
    lib.rs              app wiring, command registration, shutdown cleanup
    error.rs            AppError (serialised to the UI as {code, message})
    state.rs            AppState shared through tauri::State
    paths.rs            data-dir layout
    settings.rs         non-secret settings (JSON file)
    util.rs
    platform/           every unsafe Win32 call lives here
      dpapi.rs          CryptProtectData / CryptUnprotectData
      handle.rs         RAII HANDLE
      process.rs        snapshot, open, exit code, stats, limits (Job Objects), trim
      window.rs         find main window, focus/minimise/close, retitle
      singleton.rs      dedicated thread that owns Roblox's singleton mutex
      shell.rs          ShellExecute for protocol launches
    vault/
      keystore.rs       DEK generation and wrapping (DPAPI + Argon2id/XChaCha20-Poly1305)
      db.rs             SQLCipher connection and migrations
      repo.rs           accounts / groups / profiles queries
      models.rs
      mod.rs            VaultHandle: create / unlock / lock / change password
    roblox/
      api.rs            users, CSRF, auth ticket, share links, avatars
      launch_args.rs    PlaceLauncher URL, CLI args, roblox-player: URI
    launcher/
      target.rs         parse place IDs, game links, private-server and share links
      install.rs        detect official and bootstrapper installs, protocol handler
      profile.rs        performance profile → FastFlags and resource limits
      fflags.rs         temporary ClientAppSettings overlay with crash-safe backups
      spawn.rs          Direct and Protocol spawn and PID attribution
    engine/
      mod.rs            Engine: session registry, events, public API
      session.rs        session types and states
      launch.rs         batch orchestration and the per-session launch pipeline
      supervisor.rs     monitor loop, rejoin/restart policy, window actions
      logwatch.rs       Roblox log claiming and tailing
    commands/           thin #[tauri::command] wrappers
src/                    React 19 UI
  lib/api.ts            typed invoke() wrappers and event subscriptions
  lib/types.ts          mirrors of the Rust DTOs
  pages/                Unlock, Accounts, Launch, Monitor, Settings
  components/
  styles/
```

## Data on disk (`%LOCALAPPDATA%\com.h3nrx.roblox-launcher\`)

| File | Contents |
| --- | --- |
| `vault.key` | DPAPI blob (+ Argon2 params if a master password is set). Useless without the same Windows user. |
| `vault.db` | SQLCipher database: accounts (with cookies), groups, notes, profiles. |
| `settings.json` | Launch mode, rejoin policy and similar. No secrets. |
| `fflag-backups/` | Original `ClientAppSettings.json` contents while an overlay is active. |

## Known limits

- Roblox only honours FastFlags on its allow-list. Others are written but ignored.
- In Protocol mode with a bootstrapper, the bootstrapper rewrites `ClientAppSettings.json`, so per-launch flags are skipped (with a warning). Use Direct mode or the bootstrapper's own flag editor.
- Disconnect detection reads Roblox's own log format, which can change between client versions. Patterns live in `engine/logwatch.rs`.
