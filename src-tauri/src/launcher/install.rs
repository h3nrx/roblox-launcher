//! Finds Roblox client installs (official and community bootstrappers) and the registered
//! `roblox-player:` protocol handler.

use std::path::{Path, PathBuf};

use serde::Serialize;
use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
use winreg::RegKey;

use crate::error::{AppError, AppResult};
use crate::platform::process::ROBLOX_PLAYER_EXE;
use crate::settings::{AppSettings, LaunchMode};
use crate::util::system_time_ms;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    Official,
    Bloxstrap,
    Fishstrap,
    Voidstrap,
    Custom,
    Unknown,
}

impl InstallKind {
    fn from_path(p: &Path) -> Self {
        let s = p.to_string_lossy().to_lowercase();
        if s.contains("bloxstrap") {
            Self::Bloxstrap
        } else if s.contains("fishstrap") {
            Self::Fishstrap
        } else if s.contains("voidstrap") {
            Self::Voidstrap
        } else if s.contains("roblox") {
            Self::Official
        } else {
            Self::Unknown
        }
    }

    pub fn is_bootstrapper(self) -> bool {
        matches!(self, Self::Bloxstrap | Self::Fishstrap | Self::Voidstrap | Self::Unknown)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientInstall {
    pub kind: InstallKind,
    pub exe: PathBuf,
    pub version_dir: PathBuf,
    pub version: String,
    pub modified_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolHandler {
    pub command: String,
    pub exe: Option<PathBuf>,
    pub kind: InstallKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    pub installs: Vec<ClientInstall>,
    pub protocol_handler: Option<ProtocolHandler>,
    /// What Direct mode would launch with the current settings.
    pub direct_choice: Option<ClientInstall>,
}

/// How a client gets started for one launch.
#[derive(Debug, Clone)]
pub enum LaunchRoute {
    Direct(ClientInstall),
    Protocol {
        handler: ProtocolHandler,
        /// Where a FastFlag overlay can be written, if the handler won't overwrite it.
        flags_dir: Option<PathBuf>,
    },
}

impl LaunchRoute {
    pub fn flags_dir(&self) -> Option<&Path> {
        match self {
            Self::Direct(i) => Some(&i.version_dir),
            Self::Protocol { flags_dir, .. } => flags_dir.as_deref(),
        }
    }
}

fn search_roots(local_appdata: &Path) -> Vec<PathBuf> {
    let mut roots = vec![
        local_appdata.join("Roblox").join("Versions"),
        local_appdata.join("Bloxstrap"),
        local_appdata.join("Fishstrap"),
        local_appdata.join("Voidstrap"),
    ];
    if let Some(pf) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(pf).join("Roblox").join("Versions"));
    }
    roots
}

fn find_players(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_file() && entry.file_name().eq_ignore_ascii_case(ROBLOX_PLAYER_EXE) {
            out.push(path);
        } else if ft.is_dir() && depth > 0 {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !matches!(name.as_str(), "logs" | "downloads" | "modifications" | "content" | "platformcontent") {
                find_players(&path, depth - 1, out);
            }
        }
    }
}

fn install_from_exe(exe: PathBuf, kind: Option<InstallKind>) -> Option<ClientInstall> {
    let version_dir = exe.parent()?.to_path_buf();
    let modified_ms = std::fs::metadata(&exe)
        .and_then(|m| m.modified())
        .map(system_time_ms)
        .unwrap_or_default();
    Some(ClientInstall {
        kind: kind.unwrap_or_else(|| InstallKind::from_path(&exe)),
        version: version_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        version_dir,
        exe,
        modified_ms,
    })
}

pub fn detect_installs(local_appdata: &Path) -> Vec<ClientInstall> {
    let mut exes = Vec::new();
    for root in search_roots(local_appdata) {
        find_players(&root, 3, &mut exes);
    }
    let mut installs: Vec<_> = exes.into_iter().filter_map(|e| install_from_exe(e, None)).collect();
    installs.sort_by_key(|i| std::cmp::Reverse(i.modified_ms));
    installs.dedup_by(|a, b| a.exe == b.exe);
    installs
}

pub fn protocol_handler() -> Option<ProtocolHandler> {
    let read = |root: RegKey, path: &str| -> Option<String> {
        root.open_subkey(path).ok()?.get_value::<String, _>("").ok()
    };
    let command = read(RegKey::predef(HKEY_CURRENT_USER), r"Software\Classes\roblox-player\shell\open\command")
        .or_else(|| read(RegKey::predef(HKEY_CLASSES_ROOT), r"roblox-player\shell\open\command"))?;
    let exe = parse_command_exe(&command);
    let kind = exe.as_deref().map_or(InstallKind::Unknown, InstallKind::from_path);
    Some(ProtocolHandler { command, exe, kind })
}

fn parse_command_exe(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    let exe = match cmd.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => cmd.split_whitespace().next()?,
    };
    (!exe.is_empty()).then(|| PathBuf::from(exe))
}

/// Picks the install Direct mode uses: the configured path, else the newest install of the
/// same family as the protocol handler (the one the user keeps up to date), else the newest.
fn direct_choice(
    settings: &AppSettings,
    installs: &[ClientInstall],
    handler: Option<&ProtocolHandler>,
) -> Option<ClientInstall> {
    if let Some(path) = &settings.client_path {
        return install_from_exe(path.clone(), Some(InstallKind::Custom)).filter(|i| i.exe.is_file());
    }
    let preferred = handler.map(|h| h.kind);
    installs
        .iter()
        .find(|i| Some(i.kind) == preferred)
        .or_else(|| installs.first())
        .cloned()
}

pub fn report(settings: &AppSettings, local_appdata: &Path) -> InstallReport {
    let installs = detect_installs(local_appdata);
    let protocol_handler = protocol_handler();
    let direct_choice = direct_choice(settings, &installs, protocol_handler.as_ref());
    InstallReport {
        installs,
        protocol_handler,
        direct_choice,
    }
}

pub fn resolve_route(settings: &AppSettings, local_appdata: &Path) -> AppResult<LaunchRoute> {
    let installs = detect_installs(local_appdata);
    let handler = protocol_handler();
    match settings.launch_mode {
        LaunchMode::Direct => direct_choice(settings, &installs, handler.as_ref())
            .map(LaunchRoute::Direct)
            .ok_or_else(|| {
                AppError::Launch(
                    "no RobloxPlayerBeta.exe found. Install Roblox (or run your bootstrapper once), or set the client path in Settings."
                        .into(),
                )
            }),
        LaunchMode::Protocol => {
            let handler = handler.ok_or_else(|| {
                AppError::Launch("no roblox-player: protocol handler is registered".into())
            })?;
            // Bootstrappers rewrite ClientAppSettings.json themselves, so only overlay
            // flags when the official client handles the launch.
            let flags_dir = (!handler.kind.is_bootstrapper())
                .then(|| installs.iter().find(|i| i.kind == InstallKind::Official))
                .flatten()
                .map(|i| i.version_dir.clone());
            Ok(LaunchRoute::Protocol { handler, flags_dir })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_handler_commands() {
        assert_eq!(
            parse_command_exe(r#""C:\Users\x\AppData\Local\Bloxstrap\Bloxstrap.exe" -player "%1""#),
            Some(PathBuf::from(r"C:\Users\x\AppData\Local\Bloxstrap\Bloxstrap.exe"))
        );
        assert_eq!(
            parse_command_exe(r"C:\Roblox\RobloxPlayerLauncher.exe %1"),
            Some(PathBuf::from(r"C:\Roblox\RobloxPlayerLauncher.exe"))
        );
    }

    #[test]
    fn classifies_paths() {
        assert_eq!(InstallKind::from_path(Path::new(r"C:\a\Fishstrap\x.exe")), InstallKind::Fishstrap);
        assert_eq!(
            InstallKind::from_path(Path::new(r"C:\a\Roblox\Versions\v\RobloxPlayerBeta.exe")),
            InstallKind::Official
        );
    }
}
