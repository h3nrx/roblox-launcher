//! Turns what a user pastes (place ID, game link, private-server link, share link, …)
//! into a structured join target.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum JoinTarget {
    Place { place_id: u64 },
    Server { place_id: u64, job_id: String },
    PrivateServer { place_id: u64, link_code: String },
    /// `roblox.com/share?code=…&type=Server`; resolved to `PrivateServer` at launch.
    ShareLink { code: String },
    FollowUser { user_id: u64 },
}

impl JoinTarget {
    pub fn label(&self) -> String {
        match self {
            Self::Place { place_id } => format!("Place {place_id}"),
            Self::Server { place_id, job_id } => {
                format!("Place {place_id} · server {}", &job_id[..job_id.len().min(8)])
            }
            Self::PrivateServer { place_id, .. } => format!("Place {place_id} · private server"),
            Self::ShareLink { .. } => "Private server (share link)".into(),
            Self::FollowUser { user_id } => format!("Follow user {user_id}"),
        }
    }
}

fn is_job_id(s: &str) -> bool {
    s.len() == 36
        && s.chars().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn is_link_code(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn num(s: &str) -> Option<u64> {
    s.parse().ok().filter(|n| *n > 0)
}

pub fn parse(input: &str) -> AppResult<JoinTarget> {
    let s = input.trim();
    let invalid = || {
        AppError::Invalid(
            "Enter a place ID, a game or private-server link, a share link, or user:<id> to follow someone".into(),
        )
    };
    if s.is_empty() {
        return Err(invalid());
    }

    if let Some(id) = num(s) {
        return Ok(JoinTarget::Place { place_id: id });
    }

    // "<placeId> <jobId>"
    if let Some((a, b)) = s.split_once(char::is_whitespace) {
        if let (Some(place_id), true) = (num(a.trim()), is_job_id(b.trim())) {
            return Ok(JoinTarget::Server {
                place_id,
                job_id: b.trim().to_lowercase(),
            });
        }
    }

    for prefix in ["user:", "follow:"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            return num(rest.trim())
                .map(|user_id| JoinTarget::FollowUser { user_id })
                .ok_or_else(invalid);
        }
    }

    let normalized = if s.starts_with("roblox.com") || s.starts_with("www.roblox.com") {
        format!("https://{s}")
    } else {
        s.to_string()
    };
    let url = Url::parse(&normalized).map_err(|_| invalid())?;

    let host_ok = match url.scheme() {
        "http" | "https" => url
            .host_str()
            .is_some_and(|h| h == "roblox.com" || h.ends_with(".roblox.com")),
        "roblox" => true,
        _ => false,
    };
    if !host_ok {
        return Err(invalid());
    }

    let param = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.into_owned())
    };
    let segments: Vec<String> = url
        .path_segments()
        .map(|it| it.filter(|p| !p.is_empty()).map(str::to_lowercase).collect())
        .unwrap_or_default();
    let path_place = segments
        .iter()
        .position(|p| p == "games")
        .and_then(|i| segments.get(i + 1))
        .and_then(|id| num(id));

    // roblox.com/share?code=…&type=Server
    if segments.first().map(String::as_str) == Some("share") {
        let code = param("code").filter(|c| is_link_code(c)).ok_or_else(invalid)?;
        return match param("type").as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("server") | None => Ok(JoinTarget::ShareLink { code }),
            _ => Err(AppError::Invalid("Only private-server share links can be joined".into())),
        };
    }

    // roblox.com/users/<id>/profile
    if segments.first().map(String::as_str) == Some("users") {
        if let Some(user_id) = segments.get(1).and_then(|s| num(s)) {
            return Ok(JoinTarget::FollowUser { user_id });
        }
    }

    let place_id = param("placeId").as_deref().and_then(num).or(path_place);

    if let (Some(place_id), Some(code)) = (place_id, param("privateServerLinkCode").or_else(|| param("linkCode"))) {
        if is_link_code(&code) {
            return Ok(JoinTarget::PrivateServer {
                place_id,
                link_code: code,
            });
        }
    }

    if let (Some(place_id), Some(job)) = (place_id, param("gameInstanceId").or_else(|| param("gameId"))) {
        if is_job_id(&job) {
            return Ok(JoinTarget::Server {
                place_id,
                job_id: job.to_lowercase(),
            });
        }
    }

    place_id
        .map(|place_id| JoinTarget::Place { place_id })
        .ok_or_else(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "6b3c1f2a-1234-4abc-9def-0123456789ab";

    #[test]
    fn place_id() {
        assert_eq!(parse(" 1818 ").unwrap(), JoinTarget::Place { place_id: 1818 });
    }

    #[test]
    fn game_link() {
        assert_eq!(
            parse("https://www.roblox.com/games/920587237/Adopt-Me").unwrap(),
            JoinTarget::Place { place_id: 920587237 }
        );
        assert_eq!(
            parse("roblox.com/games/920587237").unwrap(),
            JoinTarget::Place { place_id: 920587237 }
        );
    }

    #[test]
    fn private_server() {
        assert_eq!(
            parse("https://www.roblox.com/games/123/Name?privateServerLinkCode=abcDEF123").unwrap(),
            JoinTarget::PrivateServer {
                place_id: 123,
                link_code: "abcDEF123".into()
            }
        );
    }

    #[test]
    fn share_link() {
        assert_eq!(
            parse("https://www.roblox.com/share?code=a1b2c3&type=Server").unwrap(),
            JoinTarget::ShareLink { code: "a1b2c3".into() }
        );
        assert!(parse("https://www.roblox.com/share?code=a1b2c3&type=Profile").is_err());
    }

    #[test]
    fn server_by_job() {
        let want = JoinTarget::Server {
            place_id: 55,
            job_id: JOB.into(),
        };
        assert_eq!(parse(&format!("55 {JOB}")).unwrap(), want);
        assert_eq!(
            parse(&format!("https://www.roblox.com/games/start?placeId=55&gameInstanceId={JOB}")).unwrap(),
            want
        );
        assert_eq!(
            parse(&format!("roblox://experiences/start?placeId=55&gameInstanceId={JOB}")).unwrap(),
            want
        );
    }

    #[test]
    fn follow_user() {
        assert_eq!(parse("user:42").unwrap(), JoinTarget::FollowUser { user_id: 42 });
        assert_eq!(
            parse("https://www.roblox.com/users/42/profile").unwrap(),
            JoinTarget::FollowUser { user_id: 42 }
        );
    }

    #[test]
    fn rejects_foreign_hosts_and_junk() {
        assert!(parse("https://evil.example/games/1").is_err());
        assert!(parse("hello").is_err());
        assert!(parse("0").is_err());
    }
}
