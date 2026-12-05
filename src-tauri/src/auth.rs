//! Sign-in through Roblox's own login page.
//!
//! Opens roblox.com/login in a private (InPrivate) webview with no access to the app's
//! commands, waits for the user to finish (including 2-step verification), reads the
//! `.ROBLOSECURITY` cookie through the native cookie API, then closes the window.
//! The password never passes through this app.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use crate::error::AppResult;
use crate::roblox::api::{RobloxApi, COOKIE_NAME};
use crate::vault::models::Account;
use crate::vault::VaultHandle;

pub const EVT_LOGIN: &str = "auth://login";
const LOGIN_URL: &str = "https://www.roblox.com/login";
const POLL: Duration = Duration::from_millis(1000);
const TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum LoginEvent {
    Success { login_id: String, account: Box<Account> },
    Cancelled { login_id: String },
    Error { login_id: String, message: String },
}

pub fn begin_login(app: &AppHandle, vault: Arc<VaultHandle>, api: RobloxApi) -> AppResult<String> {
    vault.with(|_| Ok(()))?; // must be unlocked to store the result

    let login_id = Uuid::new_v4().simple().to_string();
    let label = format!("login-{login_id}");
    WebviewWindowBuilder::new(app, &label, WebviewUrl::External(LOGIN_URL.parse().expect("static url")))
        .title("Sign in to Roblox")
        .inner_size(500.0, 760.0)
        .center()
        .incognito(true)
        .build()?;

    let app = app.clone();
    let id = login_id.clone();
    tauri::async_runtime::spawn(async move {
        let event = watch_login(&app, &label, &id, &vault, &api).await;
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.destroy();
        }
        let _ = app.emit(EVT_LOGIN, event);
    });
    Ok(login_id)
}

async fn watch_login(app: &AppHandle, label: &str, id: &str, vault: &VaultHandle, api: &RobloxApi) -> LoginEvent {
    let started = Instant::now();
    let roblox: tauri::Url = "https://www.roblox.com/".parse().expect("static url");
    while started.elapsed() < TIMEOUT {
        tokio::time::sleep(POLL).await;
        let Some(window) = app.get_webview_window(label) else {
            return LoginEvent::Cancelled { login_id: id.into() };
        };
        let Ok(cookies) = window.cookies_for_url(roblox.clone()) else {
            continue;
        };
        let Some(cookie) = cookies
            .iter()
            .find(|c| c.name() == COOKIE_NAME && !c.value().is_empty())
            .map(|c| zeroize::Zeroizing::new(c.value().to_string()))
        else {
            continue;
        };
        let _ = window.hide();
        return match api.authenticated_user(&cookie).await {
            Ok(user) => match vault.with(|v| v.upsert_account(&user, &cookie)) {
                Ok(account) => LoginEvent::Success {
                    login_id: id.into(),
                    account: Box::new(account),
                },
                Err(e) => LoginEvent::Error {
                    login_id: id.into(),
                    message: e.to_string(),
                },
            },
            Err(e) => LoginEvent::Error {
                login_id: id.into(),
                message: e.to_string(),
            },
        };
    }
    LoginEvent::Error {
        login_id: id.into(),
        message: "Sign-in timed out".into(),
    }
}
