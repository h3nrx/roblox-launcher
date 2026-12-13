<div align="center">

[English](README.md) · **Deutsch**

<img src="src-tauri/icons/icon.png" width="88" alt="Roblox-Launcher-Logo">

# Roblox Launcher

**Jeder Roblox-Account. Ein Start.**<br>
Mehrere unabhängige Roblox-Clients nebeneinander, mit Rejoin bei Verbindungsabbruch, Neustart bei Absturz, CPU und RAM live und Leistungsprofilen pro Start.

[![Release](https://img.shields.io/github/v/release/h3nrx/roblox-launcher?style=flat-square&color=111&label=release)](https://github.com/h3nrx/roblox-launcher/releases/latest)
[![Lizenz](https://img.shields.io/badge/Lizenz-GPL--3.0-111?style=flat-square)](LICENSE)
[![Windows](https://img.shields.io/badge/Windows_10_·_11-111?style=flat-square&logo=windows&logoColor=white)](#installation)
[![Tauri](https://img.shields.io/badge/Tauri_2-111?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-111?style=flat-square&logo=rust&logoColor=white)](#so-funktionierts)

[Funktionen](#funktionen) · [Installation](#installation) · [So funktioniert's](#so-funktionierts) · [Datenschutz](#datenschutz) · [Selbst bauen](#selbst-bauen) · [Lizenz](#lizenz) · [Changelog](CHANGELOG.md)

<br>

<img src=".github/assets/home.jpg" alt="Startseite mit Schnellstart, Live-Werten und laufenden Clients" width="100%">

</div>

<br>

## Warum

Alts in Roblox laufen zu lassen heißt meistens: Browser-Sitzungen, ein Mutex-Tool, ein FastFlag-Editor und der Task-Manager. Der Roblox Launcher macht das in **einer kleinen App**: Accounts auswählen, Spiel-Link einfügen, starten. Jeder Client meldet sich mit seinem eigenen Account an, und der Roblox Launcher behält alle im Blick. Eine einzige `.exe`, kein Installer, kein eigenes Konto.

<br>

## Funktionen

<table>
<tr>
<td width="50%" valign="top">

**👥 Accounts**
- Anmelden über die Roblox-Seite selbst oder Cookie einfügen
- Gruppen, Favoriten, Aliase und Notizen
- Zeigt, welche Accounts sich neu anmelden müssen

**🚀 Starten**
- Mehrere Clients gleichzeitig, jeder mit eigenem Account
- Place-IDs, Spiel-Links, Private-Server- und Share-Links
- Nacheinander (wartet, bis jeder drin ist) oder parallel
- Alle Favoriten mit einem Klick von der Startseite

**🛡️ Zuverlässigkeit**
- Rejoin nach Verbindungsabbruch, wenn möglich auf denselben Server
- Neustart nach Absturz, mit Limits, damit nichts endlos läuft
- Teleports und gewolltes Verlassen werden ignoriert

</td>
<td width="50%" valign="top">

**📈 Monitor**
- CPU und RAM live pro Client, mit Graphen
- Fokussieren, minimieren, RAM freigeben, rejoinen oder schließen
- Schließen beendet den ganzen Prozessbaum des Clients

**⚙️ Leistungsprofile**
- FPS-Limit, Grafikstufe, Renderer und eigene FastFlags
- CPU-Limit, RAM-Limit und Prozesspriorität
- Nur aktiv, solange der Client läuft, danach wird alles zurückgesetzt

**✨ Überall**
- Befehlspalette (`Strg + K`) und Seiten-Shortcuts (`Strg + 1–5`)
- Läuft mit dem offiziellen Client, Bloxstrap, Fishstrap und Voidstrap
- Drei dunkle Designs

</td>
</tr>
</table>

<br>

<div align="center">
<img src=".github/assets/monitor.jpg" alt="Monitor mit CPU und RAM pro Client" width="49%">
<img src=".github/assets/launch.jpg" alt="Mehrere Accounts starten" width="49%">
</div>

<br>

## Installation

**Du brauchst:** Windows 10 oder 11 (64-Bit). Den offiziellen Roblox Player kannst du unter **Settings → Roblox client** installieren und aktualisieren. Eine vorhandene Installation über einen Bootstrapper kannst du ebenfalls nutzen.

1. Lade **`Roblox-Launcher.exe`** aus dem [neuesten Release](https://github.com/h3nrx/roblox-launcher/releases/latest) herunter.
2. Leg sie in einen eigenen Ordner und starte sie.
3. Die `.exe` ist nicht signiert, deshalb warnt Windows SmartScreen beim ersten Start eventuell: **Weitere Informationen → Trotzdem ausführen**.
4. Wähle, wie dein Tresor geschützt wird (nur Windows oder zusätzlich mit Master-Passwort), und füge deinen ersten Account hinzu.

> [!TIP]
> Schließ Roblox-Fenster, die du selbst geöffnet hast, bevor du aus dem Roblox Launcher startest. Mehrere Clients gehen nur, solange der Roblox Launcher die Einzelinstanz-Sperre von Roblox hält, und die bekommt er nicht, wenn schon ein anderer Client sie hat.

<br>

## So funktioniert's

- **Mehrere Clients.** Roblox erlaubt nur einen Client, indem es eine benannte Sperre hält. Der Roblox Launcher hält diese Sperre selbst, dadurch starten alle weiteren Clients ganz normal. Keine Roblox-Datei und kein Speicher wird verändert.
- **Ein Account pro Client.** Jeder Start bekommt ein eigenes Einmal-Ticket aus dem Cookie dieses Accounts. Accounts teilen sich nie eine Sitzung.
- **Temporäre Einstellungen.** FastFlags landen nur so lange in der `ClientAppSettings.json`, wie die Clients laufen, die sie nutzen. Die Originaldatei wird gesichert und zurückgeschrieben, wenn der letzte Client endet, der Roblox Launcher beendet wird oder beim nächsten Start nach einem Absturz.
- **Limits.** CPU- und RAM-Limits nutzen Windows Job Objects, die mit dem Prozess enden.
- **Rejoin.** Der Roblox Launcher liest die Logdatei des Clients, um Beitritte, Teleports und Abbrüche zu erkennen.

Mehr Details in [ARCHITECTURE.md](ARCHITECTURE.md) (Englisch).

<br>

<div align="center">
<img src=".github/assets/accounts.jpg" alt="Accounts" width="49%">
<img src=".github/assets/settings.jpg" alt="Einstellungen" width="49%">
</div>

<br>

## Datenschutz

- Accounts und Cookies liegen **nur auf diesem PC**, in einer verschlüsselten SQLCipher-Datenbank in `%LOCALAPPDATA%\com.h3nrx.roblox-launcher`.
- Der Datenbankschlüssel ist an deinen Windows-Benutzer gebunden (DPAPI) und optional zusätzlich an ein Master-Passwort (Argon2id + XChaCha20-Poly1305).
- Cookies gehen nur an `roblox.com`, zum Anmelden und Starten. In der App werden sie nach dem Hinzufügen nie wieder angezeigt.
- Keine Telemetrie, keine Analyse, keine eigenen Server.

<br>

## Selbst bauen

Du brauchst Rust (MSVC-Toolchain), die Visual Studio Build Tools mit C++-Workload, Node.js 20+ und ein **Windows-Perl** wie [Strawberry Perl](https://strawberryperl.com/) (OpenSSL für SQLCipher wird aus dem Quellcode gebaut; das Perl von Git Bash funktioniert nicht).

```powershell
winget install StrawberryPerl.StrawberryPerl
npm install
npm run tauri dev
```

Portable Release-Version: `.\release.ps1 -Version 1.0.0 -BuildOnly` (schreibt `release\Roblox-Launcher.exe`).

Prüfen: `npx tsc -b` sowie `cargo test` / `cargo clippy --all-targets` in `src-tauri`.

<br>

## Hinweis

Der Roblox Launcher hat nichts mit Roblox Corporation zu tun und wird nicht von ihr unterstützt. Mehrere Accounts gleichzeitig zu nutzen kann gegen die Regeln einzelner Spiele verstoßen. Du bist selbst dafür verantwortlich, wie du es nutzt.

## Lizenz

[GPL-3.0](LICENSE)
