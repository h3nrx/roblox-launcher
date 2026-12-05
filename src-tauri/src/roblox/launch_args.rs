//! Builds the same launch parameters the website's Play button hands to the client.

use rand::Rng;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::launcher::target::JoinTarget;
use crate::util::now_ms;

const PLACE_LAUNCHER: &str = "https://www.roblox.com/Game/PlaceLauncher.ashx";

pub struct LaunchArgs {
    ticket: Zeroizing<String>,
    place_launcher_url: String,
    browser_tracker_id: u64,
    launch_time_ms: i64,
}

impl LaunchArgs {
    /// `target` must already be resolved (no share links).
    pub fn new(ticket: Zeroizing<String>, target: &JoinTarget) -> Self {
        let browser_tracker_id = rand::thread_rng().gen_range(100_000_000_000u64..999_999_999_999);
        Self {
            place_launcher_url: place_launcher_url(target, browser_tracker_id),
            ticket,
            browser_tracker_id,
            launch_time_ms: now_ms(),
        }
    }

    /// Command line for `RobloxPlayerBeta.exe`.
    pub fn direct_args(&self) -> Vec<String> {
        vec![
            "--app".into(),
            "-t".into(),
            self.ticket.to_string(),
            "-j".into(),
            self.place_launcher_url.clone(),
            "-b".into(),
            self.browser_tracker_id.to_string(),
            format!("--launchtime={}", self.launch_time_ms),
            "--rloc".into(),
            "en_us".into(),
            "--gloc".into(),
            "en_us".into(),
        ]
    }

    /// `roblox-player:` URI for whatever protocol handler is registered.
    pub fn protocol_uri(&self) -> Zeroizing<String> {
        Zeroizing::new(format!(
            "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{}+placelauncherurl:{}+browsertrackerid:{}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp",
            self.ticket.as_str(),
            self.launch_time_ms,
            urlencoding::encode(&self.place_launcher_url),
            self.browser_tracker_id,
        ))
    }
}

fn place_launcher_url(target: &JoinTarget, tracker: u64) -> String {
    let attempt = Uuid::new_v4();
    let q = |pairs: &[(&str, String)]| {
        pairs
            .iter()
            .map(|(k, v)| format!("{k}={}", urlencoding::encode(v)))
            .collect::<Vec<_>>()
            .join("&")
    };
    let query = match target {
        JoinTarget::Place { place_id } => q(&[
            ("request", "RequestGame".into()),
            ("browserTrackerId", tracker.to_string()),
            ("placeId", place_id.to_string()),
            ("isPlayTogetherGame", "false".into()),
            ("joinAttemptId", attempt.to_string()),
            ("joinAttemptOrigin", "PlayButton".into()),
        ]),
        JoinTarget::Server { place_id, job_id } => q(&[
            ("request", "RequestGameJob".into()),
            ("browserTrackerId", tracker.to_string()),
            ("placeId", place_id.to_string()),
            ("gameId", job_id.clone()),
            ("isPlayTogetherGame", "false".into()),
            ("joinAttemptId", attempt.to_string()),
            ("joinAttemptOrigin", "publicServerListJoin".into()),
        ]),
        JoinTarget::PrivateServer { place_id, link_code } => q(&[
            ("request", "RequestPrivateGame".into()),
            ("browserTrackerId", tracker.to_string()),
            ("placeId", place_id.to_string()),
            ("linkCode", link_code.clone()),
            ("joinAttemptId", attempt.to_string()),
            ("joinAttemptOrigin", "privateServerListJoin".into()),
        ]),
        JoinTarget::FollowUser { user_id } => q(&[
            ("request", "RequestFollowUser".into()),
            ("browserTrackerId", tracker.to_string()),
            ("userId", user_id.to_string()),
            ("joinAttemptId", attempt.to_string()),
            ("joinAttemptOrigin", "followUser".into()),
        ]),
        // Resolved to PrivateServer before a launch; kept total for safety.
        JoinTarget::ShareLink { .. } => q(&[("request", "RequestGame".into())]),
    };
    format!("{PLACE_LAUNCHER}?{query}")
}
