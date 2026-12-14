# Roblox Launcher · Handbuch

[Projektübersicht](../README.de.md) · [English](guide.md) · [Changelog](../CHANGELOG.md)

## Funktionen

### Accounts

- Anmelden über die Roblox-Seite selbst oder Cookie einfügen
- Gruppen, Favoriten, Aliase und Notizen
- Zeigt, welche Accounts sich neu anmelden müssen

### Starten

- Mehrere Clients gleichzeitig, jeder mit eigenem Account
- Place-IDs, Spiel-Links, Private-Server- und Share-Links
- Nacheinander (wartet, bis jeder drin ist) oder parallel
- Alle Favoriten mit einem Klick von der Startseite

### Zuverlässigkeit

- Rejoin nach Verbindungsabbruch, wenn möglich auf denselben Server
- Neustart nach Absturz, mit Limits, damit nichts endlos läuft
- Teleports und gewolltes Verlassen werden ignoriert

### Monitor

- CPU und RAM live pro Client, mit Graphen
- Fokussieren, minimieren, RAM freigeben, rejoinen oder schließen
- Schließen beendet den ganzen Prozessbaum des Clients

### Leistungsprofile

- FPS-Limit, Grafikstufe, Renderer und eigene FastFlags
- CPU-Limit, RAM-Limit und Prozesspriorität
- Nur aktiv, solange der Client läuft, danach wird alles zurückgesetzt

### Überall

- Befehlspalette (`Strg + K`) und Seiten-Shortcuts (`Strg + 1–5`)
- Läuft mit dem offiziellen Client, Bloxstrap, Fishstrap und Voidstrap
- Drei dunkle Designs

## Installation

**Du brauchst:** Windows 10 oder 11 (64-Bit). Den offiziellen Roblox Player kannst du unter **Settings → Roblox client** installieren und aktualisieren. Eine vorhandene Installation über einen Bootstrapper kannst du ebenfalls nutzen.

1. Lade **`Roblox-Launcher.exe`** aus dem [neuesten Release](https://github.com/h3nrx/roblox-launcher/releases/latest) herunter.
2. Leg sie in einen eigenen Ordner und starte sie.
3. Die `.exe` ist nicht signiert, deshalb warnt Windows SmartScreen beim ersten Start eventuell: **Weitere Informationen → Trotzdem ausführen**.
4. Wähle, wie dein Tresor geschützt wird (nur Windows oder zusätzlich mit Master-Passwort), und füge deinen ersten Account hinzu.

> [!TIP]
> Schließ Roblox-Fenster, die du selbst geöffnet hast, bevor du aus dem Roblox Launcher startest. Mehrere Clients gehen nur, solange der Roblox Launcher die Einzelinstanz-Sperre von Roblox hält, und die bekommt er nicht, wenn schon ein anderer Client sie hat.

## So funktioniert's

- **Mehrere Clients.** Roblox erlaubt nur einen Client, indem es eine benannte Sperre hält. Der Roblox Launcher hält diese Sperre selbst, dadurch starten alle weiteren Clients ganz normal. Keine Roblox-Datei und kein Speicher wird verändert.
- **Ein Account pro Client.** Jeder Start bekommt ein eigenes Einmal-Ticket aus dem Cookie dieses Accounts. Accounts teilen sich nie eine Sitzung.
- **Temporäre Einstellungen.** FastFlags landen nur so lange in der `ClientAppSettings.json`, wie die Clients laufen, die sie nutzen. Die Originaldatei wird gesichert und zurückgeschrieben, wenn der letzte Client endet, der Roblox Launcher beendet wird oder beim nächsten Start nach einem Absturz.
- **Limits.** CPU- und RAM-Limits nutzen Windows Job Objects, die mit dem Prozess enden.
- **Rejoin.** Der Roblox Launcher liest die Logdatei des Clients, um Beitritte, Teleports und Abbrüche zu erkennen.

Mehr Details in [ARCHITECTURE.md](../ARCHITECTURE.md) (Englisch).

## Datenschutz

- Accounts und Cookies liegen **nur auf diesem PC**, in einer verschlüsselten SQLCipher-Datenbank in `%LOCALAPPDATA%\com.h3nrx.roblox-launcher`.
- Der Datenbankschlüssel ist an deinen Windows-Benutzer gebunden (DPAPI) und optional zusätzlich an ein Master-Passwort (Argon2id + XChaCha20-Poly1305).
- Cookies gehen nur an `roblox.com`, zum Anmelden und Starten. In der App werden sie nach dem Hinzufügen nie wieder angezeigt.
- Keine Telemetrie, keine Analyse, keine eigenen Server.

## Selbst bauen

Du brauchst Rust (MSVC-Toolchain), die Visual Studio Build Tools mit C++-Workload, Node.js 20+ und ein **Windows-Perl** wie [Strawberry Perl](https://strawberryperl.com/) (OpenSSL für SQLCipher wird aus dem Quellcode gebaut; das Perl von Git Bash funktioniert nicht).

```powershell
winget install StrawberryPerl.StrawberryPerl
npm install
npm run tauri dev
```

Portable Release-Version: `.\release.ps1 -Version 1.0.0 -BuildOnly` (schreibt `release\Roblox-Launcher.exe`).

Prüfen: `npx tsc -b` sowie `cargo test` / `cargo clippy --all-targets` in `src-tauri`.

## Hinweis

Der Roblox Launcher hat nichts mit Roblox Corporation zu tun und wird nicht von ihr unterstützt. Mehrere Accounts gleichzeitig zu nutzen kann gegen die Regeln einzelner Spiele verstoßen. Du bist selbst dafür verantwortlich, wie du es nutzt.

## Lizenz

[GPL-3.0](../LICENSE)

## Screenshots

- [Startseite mit Schnellstart, Live-Werten und laufenden Clients](../.github/assets/home.jpg)
- [Monitor mit CPU und RAM pro Client](../.github/assets/monitor.jpg)
- [Mehrere Accounts starten](../.github/assets/launch.jpg)
- [Accounts](../.github/assets/accounts.jpg)
- [Einstellungen](../.github/assets/settings.jpg)
