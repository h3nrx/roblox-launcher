//! Data-encryption-key (DEK) generation and wrapping.
//!
//! ```text
//! DEK (32 random bytes) ──► SQLCipher raw key
//!   └─ optional: XChaCha20-Poly1305(key = Argon2id(master password, salt))
//!        └─ DPAPI (current Windows user, app-specific entropy) ──► vault.key
//! ```
//! Without a master password, the vault opens for the same Windows user only.
//! With one, both the Windows user and the password are required.

use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::platform::dpapi;
use crate::util::write_atomic;

pub type Dek = Zeroizing<[u8; 32]>;

const DPAPI_ENTROPY: &[u8] = b"roblox-launcher/vault-key/v1";
const AEAD_AAD: &[u8] = b"roblox-launcher/dek/v1";
const NONCE_LEN: usize = 24;
pub const MIN_PASSWORD_LEN: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KdfParams {
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
    salt: String,
}

impl KdfParams {
    fn fresh() -> Self {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        Self {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
            salt: B64.encode(salt),
        }
    }

    fn derive(&self, password: &str) -> AppResult<Zeroizing<[u8; 32]>> {
        let salt = B64
            .decode(&self.salt)
            .map_err(|_| AppError::Crypto("corrupt key file salt".into()))?;
        let params = Params::new(self.m_cost_kib, self.t_cost, self.p_cost, Some(32))
            .map_err(|e| AppError::Crypto(e.to_string()))?;
        let mut out = Zeroizing::new([0u8; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, out.as_mut())
            .map_err(|e| AppError::Crypto(e.to_string()))?;
        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyFile {
    version: u32,
    kdf: Option<KdfParams>,
    /// base64(DPAPI(inner)), where inner is the DEK or nonce‖XChaCha20-Poly1305(DEK).
    blob: String,
}

impl KeyFile {
    pub fn password_protected(&self) -> bool {
        self.kdf.is_some()
    }

    pub fn read(path: &Path) -> AppResult<Self> {
        let bytes = std::fs::read(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => AppError::VaultMissing,
            _ => e.into(),
        })?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn write(&self, path: &Path) -> AppResult<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    /// Wraps `dek`, adding a password layer when `password` is given.
    pub fn seal(dek: &Dek, password: Option<&str>) -> AppResult<Self> {
        let (inner, kdf) = match password {
            Some(pw) => {
                validate_password(pw)?;
                let kdf = KdfParams::fresh();
                let kek = kdf.derive(pw)?;
                let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
                let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
                let ct = cipher
                    .encrypt(
                        &nonce,
                        Payload {
                            msg: dek.as_ref(),
                            aad: AEAD_AAD,
                        },
                    )
                    .map_err(|_| AppError::Crypto("key encryption failed".into()))?;
                let mut inner = Zeroizing::new(nonce.to_vec());
                inner.extend_from_slice(&ct);
                (inner, Some(kdf))
            }
            None => (Zeroizing::new(dek.to_vec()), None),
        };
        let blob = dpapi::protect(&inner, DPAPI_ENTROPY)?;
        Ok(Self {
            version: 1,
            kdf,
            blob: B64.encode(blob),
        })
    }

    pub fn open(&self, password: Option<&str>) -> AppResult<Dek> {
        let blob = B64
            .decode(&self.blob)
            .map_err(|_| AppError::Crypto("corrupt key file".into()))?;
        let inner = dpapi::unprotect(&blob, DPAPI_ENTROPY)?;
        let mut dek = Zeroizing::new([0u8; 32]);
        match &self.kdf {
            None => {
                if inner.len() != 32 {
                    return Err(AppError::Crypto("corrupt key file".into()));
                }
                dek.copy_from_slice(&inner);
            }
            Some(kdf) => {
                let pw = password.ok_or(AppError::PasswordRequired)?;
                if inner.len() <= NONCE_LEN {
                    return Err(AppError::Crypto("corrupt key file".into()));
                }
                let kek = kdf.derive(pw)?;
                let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
                let (nonce, ct) = inner.split_at(NONCE_LEN);
                let plain = Zeroizing::new(
                    cipher
                        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad: AEAD_AAD })
                        .map_err(|_| AppError::BadPassword)?,
                );
                if plain.len() != 32 {
                    return Err(AppError::Crypto("corrupt key file".into()));
                }
                dek.copy_from_slice(&plain);
            }
        }
        Ok(dek)
    }
}

pub fn generate_dek() -> Dek {
    let mut dek = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(dek.as_mut());
    dek
}

pub fn validate_password(pw: &str) -> AppResult<()> {
    if pw.chars().count() < MIN_PASSWORD_LEN {
        return Err(AppError::Invalid(format!(
            "The master password must be at least {MIN_PASSWORD_LEN} characters"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_without_password() {
        let dek = generate_dek();
        let kf = KeyFile::seal(&dek, None).unwrap();
        assert!(!kf.password_protected());
        assert_eq!(*kf.open(None).unwrap(), *dek);
    }

    #[test]
    fn roundtrip_with_password() {
        let dek = generate_dek();
        let kf = KeyFile::seal(&dek, Some("correct horse")).unwrap();
        assert!(kf.password_protected());
        assert_eq!(*kf.open(Some("correct horse")).unwrap(), *dek);
        assert!(matches!(kf.open(Some("wrong password")), Err(AppError::BadPassword)));
        assert!(matches!(kf.open(None), Err(AppError::PasswordRequired)));
    }
}
