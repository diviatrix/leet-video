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
