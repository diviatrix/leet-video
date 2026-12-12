use crate::*;

#[tauri::command]
pub fn library_list(project_dir: String) -> Result<Vec<st_core::AssetItem>, AppError> {
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}

#[tauri::command]
pub fn library_import(
    project_dir: String,
    src: String,
) -> Result<Vec<st_core::AssetItem>, AppError> {
    st_core::import_asset(Path::new(&project_dir), Path::new(&src)).map_err(err)?;
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}

#[tauri::command]
pub fn library_delete(
    project_dir: String,
    name: String,
) -> Result<Vec<st_core::AssetItem>, AppError> {
    st_core::delete_asset(Path::new(&project_dir), &name).map_err(err)?;
    st_core::list_assets(Path::new(&project_dir)).map_err(err)
}
