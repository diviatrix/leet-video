use crate::*;

#[tauri::command]
pub async fn update_check(
    state: State<'_, AppState>,
) -> Result<Option<updater::UpdateInfo>, String> {
    let channel = state.config.lock().unwrap().update.channel;
    updater::check(channel, env!("CARGO_PKG_VERSION")).await
}

#[tauri::command]
pub fn update_set_channel(state: State<'_, AppState>, channel: String) -> Result<(), String> {
    let ch = match channel.as_str() {
        "release" => st_core::UpdateChannel::Release,
        "beta" => st_core::UpdateChannel::Beta,
        other => return Err(format!("unknown update channel: {other}")),
    };
    let path = config_path().map_err(err)?;
    let mut cfg = state.config.lock().unwrap();
    cfg.update.channel = ch;
    save_json(&path, &*cfg).map_err(err)
}

#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
) -> Result<(), String> {
    let channel = state.config.lock().unwrap().update.channel;
    let packaging = updater::packaging()?;
    updater::install(app, channel, env!("CARGO_PKG_VERSION"), &version, packaging).await
}
