#[cfg(not(windows))]
compile_error!("Roblox Launcher targets Windows only.");

mod auth;
mod commands;
mod engine;
mod error;
mod launcher;
mod paths;
mod platform;
mod roblox;
mod settings;
mod state;
mod util;
mod vault;

use tauri::{Manager, RunEvent};
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,roblox_launcher_lib=debug")),
        )
        .init();

    let app = tauri::Builder::default()
        .setup(|app| {
            let state = AppState::init(app.handle())?;
            state.engine.start();
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault::vault_status,
            commands::vault::vault_create,
            commands::vault::vault_unlock,
            commands::vault::vault_lock,
            commands::vault::vault_change_password,
            commands::accounts::list_accounts,
            commands::accounts::account_avatars,
            commands::accounts::begin_login,
            commands::accounts::import_cookie,
            commands::accounts::update_account,
            commands::accounts::set_favourite,
            commands::accounts::delete_account,
            commands::accounts::validate_accounts,
            commands::accounts::list_groups,
            commands::accounts::create_group,
            commands::accounts::update_group,
            commands::accounts::delete_group,
            commands::profiles::list_profiles,
            commands::profiles::save_profile,
            commands::profiles::delete_profile,
            commands::launch::parse_target,
            commands::launch::launch,
            commands::launch::cancel_batch,
            commands::launch::list_sessions,
            commands::launch::session_action,
            commands::system::get_settings,
            commands::system::save_settings,
            commands::system::detect_clients,
            commands::system::latest_roblox_version,
            commands::system::install_roblox,
            commands::system::multi_instance_status,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = handle.try_state::<AppState>() {
                state.engine.shutdown();
                state.vault.lock();
            }
        }
    });
}
