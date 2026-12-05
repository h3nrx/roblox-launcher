use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("The vault is locked")]
    VaultLocked,
    #[error("No vault has been created yet")]
    VaultMissing,
    #[error("A vault already exists")]
    VaultExists,
    #[error("A master password is required to unlock this vault")]
    PasswordRequired,
    #[error("Incorrect master password")]
    BadPassword,
    #[error("The saved Roblox session for this account has expired. Sign in again.")]
    CookieInvalid,
    #[error("Roblox rate-limited the request. Try again shortly.")]
    RateLimited,
    #[error("Cancelled")]
    Cancelled,
    #[error("Roblox: {0}")]
    Roblox(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("Crypto: {0}")]
    Crypto(String),
    #[error("Launch failed: {0}")]
    Launch(String),
    #[error("Database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("Network: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Windows: {0}")]
    Win(#[from] windows::core::Error),
    #[error("{0}")]
    Tauri(#[from] tauri::Error),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::VaultLocked => "vault_locked",
            Self::VaultMissing => "vault_missing",
            Self::VaultExists => "vault_exists",
            Self::PasswordRequired => "password_required",
            Self::BadPassword => "bad_password",
            Self::CookieInvalid => "cookie_invalid",
            Self::RateLimited => "rate_limited",
            Self::Cancelled => "cancelled",
            Self::Roblox(_) => "roblox",
            Self::NotFound(_) => "not_found",
            Self::Invalid(_) => "invalid",
            Self::Crypto(_) => "crypto",
            Self::Launch(_) => "launch",
            Self::Db(_) => "db",
            Self::Io(_) => "io",
            Self::Http(_) => "http",
            Self::Json(_) => "json",
            Self::Win(_) => "windows",
            Self::Tauri(_) => "tauri",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;
