use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::platform::process::{pids_by_name, ROBLOX_PLAYER_EXE};

const VERSION_URL: &str = "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer";
const INSTALLER_URL: &str = "https://setup.rbxcdn.com/RobloxPlayerInstaller.exe";
const MAX_INSTALLER_BYTES: u64 = 64 * 1024 * 1024;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxVersion {
    pub version: String,
    pub client_version_upload: String,
}

fn client(timeout: Duration) -> AppResult<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}

pub async fn latest_version() -> AppResult<RobloxVersion> {
    let response = client(Duration::from_secs(15))?
        .get(VERSION_URL)
        .send()
        .await?;
    require_ok(&response)?;
    Ok(response.json().await?)
}

fn require_ok(response: &reqwest::Response) -> AppResult<()> {
    if response.status() == reqwest::StatusCode::OK {
        return Ok(());
    }
    Err(AppError::Roblox(format!(
        "Roblox setup service returned HTTP {}.",
        response.status()
    )))
}

pub async fn install() -> AppResult<()> {
    require_closed_clients()?;
    let dir = tempfile::Builder::new()
        .prefix("roblox-launcher-setup-")
        .tempdir()?;
    let path = dir.path().join("RobloxPlayerInstaller.exe");
    let mut response = client(Duration::from_secs(120))?
        .get(INSTALLER_URL)
        .send()
        .await?;
    require_ok(&response)?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_INSTALLER_BYTES)
    {
        return Err(AppError::Invalid(
            "The Roblox installer download is too large.".into(),
        ));
    }
    let mut file = std::fs::File::create_new(&path)?;
    let mut size = 0;
    while let Some(chunk) = response.chunk().await? {
        size += chunk.len() as u64;
        if size > MAX_INSTALLER_BYTES {
            return Err(AppError::Invalid(
                "The Roblox installer download is too large.".into(),
            ));
        }
        file.write_all(&chunk)?;
    }
    drop(file);

    tauri::async_runtime::spawn_blocking(move || {
        verify_publisher(&path)?;
        require_closed_clients()?;
        // Keep the temporary directory alive until Roblox Setup has exited.
        let status = Command::new(&path).current_dir(dir.path()).status()?;
        if !status.success() {
            return Err(AppError::Roblox(format!(
                "Roblox Setup did not complete successfully ({status})."
            )));
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Roblox(format!("Could not run Roblox Setup: {e}")))?
}

fn require_closed_clients() -> AppResult<()> {
    if pids_by_name(ROBLOX_PLAYER_EXE).is_empty() {
        Ok(())
    } else {
        Err(AppError::Invalid(
            "Close all Roblox clients before installing or updating Roblox.".into(),
        ))
    }
}

fn verify_publisher(path: &Path) -> AppResult<()> {
    let system_root = std::env::var_os("SystemRoot").ok_or_else(|| {
        AppError::Invalid("Could not locate Windows to verify Roblox Setup.".into())
    })?;
    let powershell =
        Path::new(&system_root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let status = Command::new(powershell)
        .args([
            "-NoProfile", "-NonInteractive", "-Command",
            r#"$ErrorActionPreference = 'Stop'
$signature = Get-AuthenticodeSignature -LiteralPath $env:ROBLOX_LAUNCHER_SETUP_FILE
if ($signature.Status -eq 'Valid' -and
    $signature.SignerCertificate.GetNameInfo([System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false) -eq 'Roblox Corporation') { exit 0 }
exit 1"#,
        ])
        .env("ROBLOX_LAUNCHER_SETUP_FILE", path)
        .creation_flags(CREATE_NO_WINDOW)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(AppError::Invalid(
            "Windows could not verify the Roblox Corporation signature. Setup was not started."
                .into(),
        ))
    }
}
