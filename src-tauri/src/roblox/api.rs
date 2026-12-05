//! Minimal Roblox web API client.
//!
//! There is no shared cookie jar: every request carries exactly one account's cookie,
//! set per call, so sessions can never bleed between accounts. Cookies only ever go to
//! `*.roblox.com` and are marked sensitive so they never appear in debug output.

use std::collections::HashMap;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, COOKIE, ORIGIN, REFERER};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub const COOKIE_NAME: &str = ".ROBLOSECURITY";
const CSRF_HEADER: &str = "x-csrf-token";
const TICKET_HEADER: &str = "rbx-authentication-ticket";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxUser {
    pub id: i64,
    pub name: String,
    pub display_name: String,
}

#[derive(Clone)]
pub struct RobloxApi {
    http: Client,
}

impl RobloxApi {
    pub fn new() -> AppResult<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .user_agent(concat!("Roblox Launcher/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .build()?;
        Ok(Self { http })
    }

    fn auth_headers(cookie: &str) -> AppResult<HeaderMap> {
        let cookie = normalize_cookie(cookie)?;
        let mut value = HeaderValue::from_str(&format!("{COOKIE_NAME}={}", cookie.as_str()))
            .map_err(|_| AppError::Invalid("The cookie contains invalid characters".into()))?;
        value.set_sensitive(true);
        let mut h = HeaderMap::new();
        h.insert(COOKIE, value);
        h.insert(REFERER, HeaderValue::from_static("https://www.roblox.com/"));
        h.insert(ORIGIN, HeaderValue::from_static("https://www.roblox.com"));
        Ok(h)
    }

    fn check(resp: &Response) -> AppResult<()> {
        match resp.status() {
            s if s.is_success() => Ok(()),
            StatusCode::UNAUTHORIZED => Err(AppError::CookieInvalid),
            StatusCode::TOO_MANY_REQUESTS => Err(AppError::RateLimited),
            s => Err(AppError::Roblox(format!("{} returned {s}", resp.url().path()))),
        }
    }

    /// POST with Roblox's CSRF dance: the first attempt returns 403 plus a token to retry with.
    async fn post_csrf(&self, cookie: &str, url: &str, body: &Value) -> AppResult<Response> {
        let headers = Self::auth_headers(cookie)?;
        let mut token: Option<HeaderValue> = None;
        for _ in 0..2 {
            let mut req = self
                .http
                .post(url)
                .headers(headers.clone())
                .header(CONTENT_TYPE, "application/json")
                .json(body);
            if let Some(t) = &token {
                req = req.header(CSRF_HEADER, t.clone());
            }
            let resp = req.send().await?;
            if resp.status() == StatusCode::FORBIDDEN {
                if let Some(t) = resp.headers().get(CSRF_HEADER).filter(|_| token.is_none()) {
                    token = Some(t.clone());
                    continue;
                }
            }
            Self::check(&resp)?;
            return Ok(resp);
        }
        Err(AppError::Roblox("CSRF negotiation failed".into()))
    }

    /// Confirms the cookie is live and returns who it belongs to.
    pub async fn authenticated_user(&self, cookie: &str) -> AppResult<RobloxUser> {
        let resp = self
            .http
            .get("https://users.roblox.com/v1/users/authenticated")
            .headers(Self::auth_headers(cookie)?)
            .send()
            .await?;
        Self::check(&resp)?;
        Ok(resp.json().await?)
    }

    /// Mints a single-use authentication ticket that the client exchanges for its own session.
    pub async fn auth_ticket(&self, cookie: &str) -> AppResult<Zeroizing<String>> {
        let resp = self
            .post_csrf(cookie, "https://auth.roblox.com/v1/authentication-ticket/", &json!({}))
            .await?;
        resp.headers()
            .get(TICKET_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(|t| Zeroizing::new(t.to_string()))
            .ok_or_else(|| AppError::Roblox("no authentication ticket in response".into()))
    }

    /// Resolves a `roblox.com/share?code=…&type=Server` link to (place ID, private-server link code).
    pub async fn resolve_share_link(&self, cookie: &str, code: &str) -> AppResult<(u64, String)> {
        let resp = self
            .post_csrf(
                cookie,
                "https://apis.roblox.com/sharelinks/v1/resolve-link",
                &json!({ "linkId": code, "linkType": "Server" }),
            )
            .await?;
        let body: Value = resp.json().await?;
        let data = &body["privateServerInviteData"];
        let place = data["placeId"].as_u64();
        let link = data["linkCode"].as_str();
        match (place, link) {
            (Some(p), Some(l)) if !l.is_empty() => Ok((p, l.to_string())),
            _ => Err(AppError::Roblox(format!(
                "share link is not a valid private-server invite ({})",
                data["status"].as_str().unwrap_or("unknown status")
            ))),
        }
    }

    /// Headshot image URLs keyed by user ID. Public endpoint, no cookie involved.
    pub async fn headshots(&self, user_ids: &[i64]) -> AppResult<HashMap<i64, String>> {
        let mut out = HashMap::new();
        for chunk in user_ids.chunks(100) {
            let ids = chunk.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            let resp = self
                .http
                .get("https://thumbnails.roblox.com/v1/users/avatar-headshot")
                .query(&[("userIds", ids.as_str()), ("size", "150x150"), ("format", "Png")])
                .send()
                .await?;
            Self::check(&resp)?;
            let body: Value = resp.json().await?;
            for item in body["data"].as_array().into_iter().flatten() {
                if let (Some(id), Some(url)) = (item["targetId"].as_i64(), item["imageUrl"].as_str()) {
                    out.insert(id, url.to_string());
                }
            }
        }
        Ok(out)
    }
}

/// Accepts a raw cookie value or a pasted `.ROBLOSECURITY=…; other=…` string.
pub fn normalize_cookie(input: &str) -> AppResult<Zeroizing<String>> {
    let mut s = input.trim();
    if let Some(pos) = s.find(&format!("{COOKIE_NAME}=")) {
        s = &s[pos + COOKIE_NAME.len() + 1..];
    }
    let s = s.split(';').next().unwrap_or("").trim().trim_matches('"');
    if s.len() < 100 || s.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::Invalid("That doesn't look like a .ROBLOSECURITY cookie".into()));
    }
    Ok(Zeroizing::new(s.to_string()))
}
