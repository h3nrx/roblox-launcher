<div align="center">

**English** · [Deutsch](README.de.md)

<img src="src-tauri/icons/icon.png" width="88" alt="Roblox Launcher logo">

# Roblox Launcher

**Every Roblox account. One launch.**<br>
Run several independent Roblox clients side by side, with rejoin on disconnect, restart on crash, live CPU and memory and per-launch performance profiles.

[![Release](https://img.shields.io/github/v/release/h3nrx/roblox-launcher?style=flat-square&color=111&label=release)](https://github.com/h3nrx/roblox-launcher/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-111?style=flat-square)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows_10_·_11-111?style=flat-square&logo=windows&logoColor=white)](#install)
[![Tauri](https://img.shields.io/badge/Tauri_2-111?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-111?style=flat-square&logo=rust&logoColor=white)](#how-it-works)

[Features](#features) · [Install](#install) · [How it works](#how-it-works) · [Privacy](#privacy) · [Build](#build-from-source) · [License](#license) · [Changelog](CHANGELOG.md)

<br>

<img src=".github/assets/home.jpg" alt="Home with quick launch, live stats and running clients" width="100%">

</div>

<br>

## Why

Running alts in Roblox usually means juggling browser sessions, a mutex tool, a FastFlag editor and Task Manager. Roblox Launcher does it in **one small app**: pick accounts, paste a game link, launch. Each client gets its own sign-in, and Roblox Launcher keeps an eye on all of them. A single `.exe`, no installer, no account of its own.

<br>

## Features

<table>
<tr>
<td width="50%" valign="top">

**👥 Accounts**
- Sign in through Roblox's own page, or paste a cookie
- Groups, favourites, aliases and notes
- Shows which accounts need to sign in again

**🚀 Launch**
- Several clients at once, each with its own account
- Place IDs, game links, private-server and share links
- One after another (waits for each to join) or in parallel
- Quick launch of all favourites from Home

**🛡️ Reliability**
- Rejoin after a disconnect, the same server if possible
- Restart after a crash, with limits so nothing loops forever
- Ignores teleports and deliberate leaves

</td>
<td width="50%" valign="top">

**📈 Monitor**
- Live CPU and memory per client, with graphs
- Focus, minimise, trim memory, rejoin or close any client
- Closing ends the client's whole process tree

**⚙️ Performance profiles**
- FPS cap, graphics level, renderer and extra FastFlags
- CPU cap, memory cap and process priority
- Only active while that client runs, then everything is put back

**✨ Everywhere**
- Command palette (`Ctrl + K`) and page shortcuts (`Ctrl + 1–5`)
- Works with the official client, Bloxstrap, Fishstrap and Voidstrap
- Three dark themes

</td>
</tr>
</table>

<br>

<div align="center">
<img src=".github/assets/monitor.jpg" alt="Monitor with live CPU and memory per client" width="49%">
<img src=".github/assets/launch.jpg" alt="Launching several accounts" width="49%">
</div>

<br>

## Install

**You need:** Windows 10 or 11 (64-bit). Install or update the official Roblox Player under **Settings → Roblox client**. You can also use an existing installation managed by a bootstrapper.

1. Download **`Roblox-Launcher.exe`** from the [latest release](https://github.com/h3nrx/roblox-launcher/releases/latest).
2. Put it in a folder of its own and start it.
3. The `.exe` isn't signed, so Windows SmartScreen may warn on the first start: **More info → Run anyway**.
4. Choose how to protect your vault (Windows only, or with a master password) and add your first account.

> [!TIP]
> Close any Roblox windows you opened yourself before launching from Roblox Launcher. Running several clients only works while Roblox Launcher holds Roblox's single-instance lock, and it can't take it while another client already has it.

<br>

## How it works

- **Several clients.** Roblox allows one client by holding a named lock. Roblox Launcher holds that lock itself, so every client after that starts normally. No Roblox file or memory is changed.
- **One account per client.** Each launch gets its own single-use sign-in ticket from that account's cookie. Accounts never share a session.
- **Temporary settings.** FastFlags go into the client's `ClientAppSettings.json` only while the clients using them run. The original file is backed up and put back when the last one exits, when Roblox Launcher quits, or on the next start after a crash.
- **Limits.** CPU and memory caps use Windows Job Objects, which end with the process.
- **Rejoin.** Roblox Launcher reads the client's own log file to see joins, teleports and disconnects.

More detail in [ARCHITECTURE.md](ARCHITECTURE.md).

<br>

<div align="center">
<img src=".github/assets/accounts.jpg" alt="Accounts" width="49%">
<img src=".github/assets/settings.jpg" alt="Settings" width="49%">
</div>

<br>

## Privacy

- Accounts and cookies are stored **only on this PC**, in an encrypted SQLCipher database in `%LOCALAPPDATA%\com.h3nrx.roblox-launcher`.
- The database key is locked to your Windows user (DPAPI), and optionally also to a master password (Argon2id + XChaCha20-Poly1305).
- Cookies are only ever sent to `roblox.com`, to sign in and start games. They are never shown in the app again after you add them.
- No telemetry, no analytics, no servers of our own.

<br>

## Build from source

You need Rust (MSVC toolchain), Visual Studio Build Tools with the C++ workload, Node.js 20+ and a **Windows-native Perl** such as [Strawberry Perl](https://strawberryperl.com/) (OpenSSL for SQLCipher is built from source; Git Bash's Perl doesn't work).

```powershell
winget install StrawberryPerl.StrawberryPerl
npm install
npm run tauri dev
```

Portable release build: `.\release.ps1 -Version 1.0.0 -BuildOnly` (writes `release\Roblox-Launcher.exe`).

Checks: `npx tsc -b`, and `cargo test` / `cargo clippy --all-targets` in `src-tauri`.

<br>

## Disclaimer

Roblox Launcher is not affiliated with or endorsed by Roblox Corporation. Using several accounts at once may be against the rules of some games. You're responsible for how you use it.

## License

[GPL-3.0](LICENSE)
