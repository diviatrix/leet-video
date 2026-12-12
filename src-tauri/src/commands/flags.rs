use crate::*;

#[tauri::command]
pub async fn import_flags() -> Result<Option<FlagSetFile>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Import flags")
        .add_filter("LeetVideo flag set", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(file.path()).map_err(|e| e.to_string())?;
    let set: FlagSetFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    set.validate()?;
    Ok(Some(set))
}

#[tauri::command]
pub async fn export_flags(flags: Vec<FlagDef>) -> Result<Option<String>, String> {
    let set = FlagSetFile::from_flags(flags);
    set.validate()?;
    let text = serde_json::to_string_pretty(&set).map_err(|e| e.to_string())?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export flags")
        .set_file_name("flags.json")
        .add_filter("LeetVideo flag set", &["json"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    std::fs::write(file.path(), text).map_err(|e| e.to_string())?;
    Ok(Some(file.path().to_string_lossy().into_owned()))
}
