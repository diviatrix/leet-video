//! Размещение файлов и атомарное чтение/запись JSON.
//!
//! Расположения файлов описаны в docs/schema.md; правило атомарности — там же.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use thiserror::Error;
use uuid::Uuid;

use crate::model::{ClipsFile, Config, Timeline};

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("не найден каталог документов ОС")]
    NoDocumentsDir,
    #[error("не найден каталог конфига ОС")]
    NoConfigDir,
    #[error("ошибка ввода-вывода {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("ошибка JSON {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

type Result<T> = std::result::Result<T, StoreError>;

fn io_err(path: &Path, source: std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

// ---------------------------------------------------------------------------
// Пути
// ---------------------------------------------------------------------------

/// Каталог данных трекера: `~/Documents/stream-tracker` (Linux) /
/// `Мои документы\stream-tracker` (Windows).
pub fn tracker_dir() -> Result<PathBuf> {
    let docs = dirs::document_dir().ok_or(StoreError::NoDocumentsDir)?;
    Ok(docs.join("stream-tracker"))
}

/// Путь к `config.json`.
pub fn config_path() -> Result<PathBuf> {
    let cfg = dirs::config_dir().ok_or(StoreError::NoConfigDir)?;
    Ok(cfg.join("stream-tracker").join("config.json"))
}

/// Stem видеофайла (`movie.mkv` → `movie`).
pub fn video_stem(video: &Path) -> String {
    video
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Путь таймлайна для stem в каталоге.
pub fn timeline_path(dir: &Path, stem: &str) -> PathBuf {
    dir.join(format!("{stem}.json"))
}

/// Путь очереди клипов для stem в каталоге.
pub fn clips_path(dir: &Path, stem: &str) -> PathBuf {
    dir.join(format!("{stem}.clips.json"))
}

/// Какие файлы проекта нашлись для видео: рядом с видео, затем в каталоге трекера.
#[derive(Debug, Default, Clone)]
pub struct ProjectFiles {
    pub timeline: Option<PathBuf>,
    pub clips: Option<PathBuf>,
}

pub fn resolve_project_files(video: &Path) -> ProjectFiles {
    let stem = video_stem(video);
    let mut files = ProjectFiles::default();
    let mut dirs_to_try: Vec<PathBuf> = Vec::new();
    if let Some(parent) = video.parent() {
        dirs_to_try.push(parent.to_path_buf());
    }
    if let Ok(td) = tracker_dir() {
        dirs_to_try.push(td);
    }
    for dir in dirs_to_try {
        if files.timeline.is_none() {
            let p = timeline_path(&dir, &stem);
            if p.exists() {
                files.timeline = Some(p);
            }
        }
        if files.clips.is_none() {
            let p = clips_path(&dir, &stem);
            if p.exists() {
                files.clips = Some(p);
            }
        }
    }
    files
}

// ---------------------------------------------------------------------------
// Атомарная запись
// ---------------------------------------------------------------------------

/// Пишет байты атомарно: временный файл рядом + `rename`.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    let tmp = dir.join(format!(
        "{}.tmp-{}",
        path.file_name()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default(),
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|e| io_err(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| io_err(path, e))?;
    Ok(())
}

/// Читает JSON. `Ok(None)`, если файла нет.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    let data = fs::read(path).map_err(|e| io_err(path, e))?;
    let value = serde_json::from_slice(&data).map_err(|e| StoreError::Json {
        path: path.to_path_buf(),
        source: e,
    })?;
    Ok(Some(value))
}

/// Пишет JSON атомарно (pretty, UTF-8).
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let data = serde_json::to_vec_pretty(value).map_err(|e| StoreError::Json {
        path: path.to_path_buf(),
        source: e,
    })?;
    atomic_write(path, &data)
}

// ---------------------------------------------------------------------------
// Конфиг
// ---------------------------------------------------------------------------

/// Загружает конфиг; если файла нет — создаёт с дефолтами.
pub fn load_or_create_config() -> Result<Config> {
    let path = config_path()?;
    match load_json::<Config>(&path)? {
        Some(cfg) => Ok(cfg),
        None => {
            let cfg = Config::default();
            save_json(&path, &cfg)?;
            Ok(cfg)
        }
    }
}

// ---------------------------------------------------------------------------
// Таймлайн и клипы
// ---------------------------------------------------------------------------

pub fn load_timeline(path: &Path) -> Result<Option<Timeline>> {
    load_json::<Timeline>(path)
}

/// Сохраняет таймлайн атомарно. См. `crate::model::merge_timeline_on_save`
/// для слияния правок редактора с маркерами трекера.
pub fn save_timeline(path: &Path, timeline: &Timeline) -> Result<()> {
    save_json(path, timeline)
}

/// Слияние-и-сохранение в один шаг: перечитывает диск, мержит и пишет.
pub fn save_timeline_merged(
    path: &Path,
    editor: &Timeline,
    known_ids: &HashSet<Uuid>,
) -> Result<Timeline> {
    let disk = load_timeline(path)?;
    let merged = crate::model::merge_timeline_on_save(editor, disk, known_ids);
    save_timeline(path, &merged)?;
    Ok(merged)
}

pub fn load_clips(path: &Path) -> Result<Option<ClipsFile>> {
    load_json::<ClipsFile>(path)
}

pub fn save_clips(path: &Path, clips: &ClipsFile) -> Result<()> {
    save_json(path, clips)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Marker, SourceInfo, SourceKind};

    fn source() -> SourceInfo {
        SourceInfo {
            kind: SourceKind::Recording,
            video_file: Some("v.mkv".into()),
            stream_started_at: None,
            recording_started_at: None,
        }
    }

    #[test]
    fn atomic_write_creates_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        atomic_write(&path, b"{}").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        atomic_write(&path, b"[1]").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"[1]");
        // временных файлов не остаётся
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn load_missing_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope.json");
        assert!(load_json::<Config>(&path).unwrap().is_none());
    }

    #[test]
    fn load_corrupt_reports_json_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        fs::write(&path, b"{oops").unwrap();
        assert!(matches!(
            load_json::<Config>(&path),
            Err(StoreError::Json { .. })
        ));
    }

    #[test]
    fn timeline_roundtrip_and_merge_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.json");

        let mut editor = Timeline::new(source());
        let seen = Marker::new(1.0, "a");
        editor.add_marker(seen.clone());
        let known: HashSet<Uuid> = [seen.id].into_iter().collect();
        save_timeline(&path, &editor).unwrap();

        // трекер дописал маркер на диск после загрузки редактора
        let mut disk = load_timeline(&path).unwrap().unwrap();
        disk.add_marker(Marker::new(2.0, "b"));
        save_timeline(&path, &disk).unwrap();

        // редактор сохранился — новый маркер трекера не потерян
        let merged = save_timeline_merged(&path, &editor, &known).unwrap();
        assert_eq!(merged.markers.len(), 2);
        let reloaded = load_timeline(&path).unwrap().unwrap();
        assert_eq!(reloaded, merged);
    }

    #[test]
    fn resolve_finds_files_beside_video() {
        let dir = tempfile::tempdir().unwrap();
        let video = dir.path().join("movie.mkv");
        fs::write(&video, b"").unwrap();
        let mut tl = Timeline::new(source());
        tl.add_marker(Marker::new(0.5, "a"));
        save_json(&timeline_path(dir.path(), "movie"), &tl).unwrap();

        let files = resolve_project_files(&video);
        assert!(files.timeline.is_some());
        assert!(files.clips.is_none());
    }

    #[test]
    fn video_stem_strips_extension() {
        assert_eq!(video_stem(Path::new("/a/b/2025-06-11.mkv")), "2025-06-11");
    }
}
