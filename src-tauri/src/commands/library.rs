use crate::*;

fn library_root(state: &State<'_, AppState>) -> Result<PathBuf, AppError> {
    let cfg = state.config.lock().unwrap();
    st_core::data_dir(&cfg.data).map_err(err)
}

#[tauri::command]
pub fn library_list(state: State<'_, AppState>) -> Result<Vec<st_core::AssetItem>, AppError> {
    let root = library_root(&state)?;
    st_core::list_assets(&root).map_err(err)
}

#[tauri::command]
pub fn library_import(
    state: State<'_, AppState>,
    src: String,
    project_dir: Option<String>,
) -> Result<st_core::AssetItem, AppError> {
    let root = match project_dir {
        Some(dir) => PathBuf::from(dir),
        None => library_root(&state)?,
    };
    st_core::import_asset(&root, Path::new(&src)).map_err(err)
}

#[tauri::command]
pub fn library_delete(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<st_core::AssetItem>, AppError> {
    let root = library_root(&state)?;
    st_core::delete_asset(&root, &name).map_err(err)?;
    st_core::list_assets(&root).map_err(err)
}
