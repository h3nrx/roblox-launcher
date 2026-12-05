//! Windows Data Protection API, scoped to the current Windows user.

use windows::core::w;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

/// Copies a DPAPI output blob, wipes the system buffer and frees it.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Zeroizing<Vec<u8>> {
    let len = out.cbData as usize;
    let copy = Zeroizing::new(std::slice::from_raw_parts(out.pbData, len).to_vec());
    std::ptr::write_bytes(out.pbData, 0, len);
    LocalFree(Some(HLOCAL(out.pbData.cast())));
    copy
}

pub fn protect(data: &[u8], entropy: &[u8]) -> AppResult<Vec<u8>> {
    let input = blob(data);
    let ent = blob(entropy);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &input,
            w!("Roblox Launcher vault key"),
            Some(&ent),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|e| AppError::Crypto(format!("DPAPI protect failed: {e}")))?;
        Ok(take(out).to_vec())
    }
}

pub fn unprotect(data: &[u8], entropy: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
    let input = blob(data);
    let ent = blob(entropy);
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&ent),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
        .map_err(|_| {
            AppError::Crypto(
                "Windows could not decrypt the vault key. The vault belongs to a different Windows user or machine."
                    .into(),
            )
        })?;
        Ok(take(out))
    }
}
