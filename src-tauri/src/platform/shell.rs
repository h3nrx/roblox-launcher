use windows::core::{w, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::wide;
use crate::error::{AppError, AppResult};

/// Opens a URI through its registered protocol handler.
pub fn open_uri(uri: &str) -> AppResult<()> {
    let target = wide(uri);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value greater than 32 on success.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(AppError::Launch(format!(
            "no handler accepted the roblox-player: link (code {})",
            result.0 as usize
        )))
    }
}
