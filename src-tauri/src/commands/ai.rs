use crate::*;

#[tauri::command]
pub async fn ai_check(settings: st_core::AiConfig) -> Result<String, AppError> {
    let client = st_ai::AiClient::new(settings).map_err(err)?;
    client.check().await.map_err(err)
}

#[tauri::command]
pub async fn ai_models(settings: st_core::AiConfig) -> Result<Vec<st_ai::AiModel>, AppError> {
    let client = st_ai::AiClient::new(settings).map_err(err)?;
    client.models().await.map_err(err)
}
