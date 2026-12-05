//! Thin, safe wrappers over the Win32 APIs the app needs. All `unsafe` lives here.

pub mod dpapi;
pub mod handle;
pub mod process;
pub mod shell;
pub mod singleton;
pub mod window;

/// NUL-terminated UTF-16 for Win32 string parameters.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}
