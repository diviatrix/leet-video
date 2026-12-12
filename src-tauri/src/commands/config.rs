use crate::commands::chat::apply_chat_window;
use crate::*;

#[tauri::command]
pub fn get_config(state: State<AppState>) -> Config {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
pub fn save_config(
    state: State<AppState>,
    app: AppHandle,
    mut config: Config,
) -> Result<(), AppError> {
    let path = config_path().map_err(err)?;
    let mut current = state.config.lock().unwrap();
    config.update = current.update.clone();
    save_json(&path, &config).map_err(err)?;
    let chat = config.chat.clone();
    *current = config;
    drop(current);
    apply_chat_window(&app, &chat);
    let _ = state.restart_tx.send(());
    Ok(())
}

#[tauri::command]
pub async fn export_profile(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export profile")
        .set_file_name("leet-video-profile.json")
        .add_filter("Profile", &["json"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let mut config = state.config.lock().unwrap().clone();
    config.ai.api_key = String::new();
    config.update = st_core::UpdateConfig::default();
    let dest = file.path().to_path_buf();
    save_json(&dest, &config).map_err(err)?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn import_profile(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<Config>, AppError> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Import profile")
        .add_filter("Profile", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let mut config: Config = st_core::load_json(&path)
        .map_err(err)?
        .ok_or_else(|| AppError::from("the profile file is empty"))?;
    {
        let current = state.config.lock().unwrap();
        config.ai.api_key = current.ai.api_key.clone();
        config.update = current.update.clone();
        drop(current);
    }
    let cfg_path = config_path().map_err(err)?;
    save_json(&cfg_path, &config).map_err(err)?;
    let chat = config.chat.clone();
    *state.config.lock().unwrap() = config.clone();
    apply_chat_window(&app, &chat);
    let _ = state.restart_tx.send(());
    Ok(Some(config))
}
