use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::engine::{LaunchBatch, LaunchRequest, SessionAction, SessionInfo};
use crate::error::AppResult;
use crate::launcher::target::{self, JoinTarget};
use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedTarget {
    target: JoinTarget,
    label: String,
}

#[tauri::command]
pub async fn parse_target(input: String) -> AppResult<ParsedTarget> {
    let target = target::parse(&input)?;
    Ok(ParsedTarget {
        label: target.label(),
        target,
    })
}

#[tauri::command]
pub async fn launch(state: State<'_, AppState>, request: LaunchRequest) -> AppResult<LaunchBatch> {
    state.engine.launch(request)
}

#[tauri::command]
pub async fn cancel_batch(state: State<'_, AppState>, batch_id: Uuid) -> AppResult<()> {
    state.engine.cancel_batch(batch_id);
    Ok(())
}

#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> AppResult<Vec<SessionInfo>> {
    Ok(state.engine.sessions())
}

#[tauri::command]
pub async fn session_action(state: State<'_, AppState>, id: Uuid, action: SessionAction) -> AppResult<()> {
    state.engine.session_action(id, action)
}
