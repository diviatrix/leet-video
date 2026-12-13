use crate::model::{
    ClipsFile, Config, DataConfig, HighlightsFile, ProjectManifest, Timeline, TracksFile,
    TranscriptFile,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("OS documents directory not found")]
    NoDocumentsDir,
    #[error("OS config directory not found")]
    NoConfigDir,
    #[error("OS data directory not found")]
    NoDataDir,
    #[error("io error {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("json error {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid asset name: {0}")]
    BadAssetName(String),
    #[error("asset not found: {0}")]
    AssetNotFound(String),
}
type Result<T> = std::result::Result<T, StoreError>;
fn io_err(path: &Path, source: std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}
pub fn tracker_dir() -> Result<PathBuf> {
    let docs = dirs::document_dir().ok_or(StoreError::NoDocumentsDir)?;
    Ok(docs.join("leet-video"))
}
pub fn config_path() -> Result<PathBuf> {
    let cfg = dirs::config_dir().ok_or(StoreError::NoConfigDir)?;
    Ok(cfg.join("leet-video").join("config.json"))
}
pub fn app_data_dir() -> Result<PathBuf> {
    let data = dirs::data_dir().ok_or(StoreError::NoDataDir)?;
    Ok(data.join("leet-video"))
}
pub fn video_stem(video: &Path) -> String {
    video
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}
pub const PROJECT_MANIFEST_FILE: &str = "project.json";
pub const TIMELINE_FILE: &str = "timeline.json";
pub const CLIPS_FILE: &str = "clips.json";
pub const TRANSCRIPT_FILE: &str = "transcript.json";
pub const HIGHLIGHTS_FILE: &str = "highlights.json";
pub const DYNAMICS_FILE: &str = "dynamics.vdyn";
pub const TRACKS_FILE: &str = "tracks.json";
pub const TRACK_CACHE_DIR: &str = "track-cache";
pub fn project_dir(video: &Path) -> PathBuf {
    let dir = video
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    dir.join(video_stem(video))
}
pub fn manifest_path(dir: &Path) -> PathBuf {
    dir.join(PROJECT_MANIFEST_FILE)
}
pub fn timeline_path(dir: &Path) -> PathBuf {
    dir.join(TIMELINE_FILE)
}
pub fn clips_path(dir: &Path) -> PathBuf {
    dir.join(CLIPS_FILE)
}
pub fn transcript_path(dir: &Path) -> PathBuf {
    dir.join(TRANSCRIPT_FILE)
}
pub fn transcript_path_for_timeline(timeline: &Path) -> PathBuf {
    let dir = timeline
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let is_project = timeline
        .file_name()
        .map(|name| name == TIMELINE_FILE)
        .unwrap_or(false)
        || manifest_path(&dir).exists();
    if is_project {
        transcript_path(&dir)
    } else {
        let stem = timeline
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        dir.join(format!("{stem}.transcript.json"))
    }
}
pub fn models_dir() -> Result<PathBuf> {
    Ok(tracker_dir()?.join("models"))
}
pub fn data_dir(data: &DataConfig) -> Result<PathBuf> {
    if !data.dir.trim().is_empty() {
        Ok(PathBuf::from(data.dir.trim()))
    } else {
        tracker_dir()
    }
}
pub fn session_json_dir(data: &DataConfig, video_dir: Option<&Path>) -> Result<PathBuf> {
    if data.same_as_records {
        if let Some(dir) = video_dir {
            return Ok(dir.to_path_buf());
        }
    }
    data_dir(data)
}
pub fn highlights_path(dir: &Path) -> PathBuf {
    dir.join(HIGHLIGHTS_FILE)
}
pub fn dynamics_path(dir: &Path) -> PathBuf {
    dir.join(DYNAMICS_FILE)
}
pub fn tracks_path(dir: &Path) -> PathBuf {
    dir.join(TRACKS_FILE)
}
pub fn load_tracks(dir: &Path) -> Result<Option<TracksFile>> {
    load_json::<TracksFile>(&tracks_path(dir))
}
pub fn save_tracks(dir: &Path, tracks: &TracksFile) -> Result<()> {
    save_json(&tracks_path(dir), tracks)
}
pub fn load_tracks_or_create(dir: &Path, video_file: &str) -> Result<TracksFile> {
    if let Some(mut tracks) = load_tracks(dir)? {
        if !tracks.tracks.is_empty() {
            if tracks.primary.is_none() {
                tracks.primary = tracks.primary_id();
                save_tracks(dir, &tracks)?;
            }
            return Ok(tracks);
        }
    }
    let tracks = TracksFile::primary(video_file, video_file);
    save_tracks(dir, &tracks)?;
    Ok(tracks)
}
pub fn track_cache_path(dir: &Path, id: &Uuid, ext: &str) -> PathBuf {
    dir.join(TRACK_CACHE_DIR).join(format!("{id}.{ext}"))
}
pub fn load_manifest(dir: &Path) -> Result<Option<ProjectManifest>> {
    load_json::<ProjectManifest>(&manifest_path(dir))
}
pub fn save_manifest(dir: &Path, manifest: &ProjectManifest) -> Result<()> {
    save_json(&manifest_path(dir), manifest)
}
pub fn move_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to).map_err(|e| io_err(to, e))?;
    fs::remove_file(from).map_err(|e| io_err(from, e))?;
    Ok(())
}
pub fn migrate_legacy_project_files(video: &Path, dir: &Path) -> Result<()> {
    let stem = video_stem(video);
    let parent = video
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let pairs = [
        (format!("{stem}.json"), TIMELINE_FILE),
        (format!("{stem}.clips.json"), CLIPS_FILE),
        (format!("{stem}.transcript.json"), TRANSCRIPT_FILE),
        (format!("{stem}.highlights.json"), HIGHLIGHTS_FILE),
        (format!("{stem}.vdyn"), DYNAMICS_FILE),
    ];
    for (legacy_name, project_name) in pairs {
        let target = dir.join(project_name);
        if target.exists() {
            continue;
        }
        let mut sources = vec![parent.clone()];
        if let Ok(td) = tracker_dir() {
            if td != parent {
                sources.push(td);
            }
        }
        for source_dir in sources {
            let source = source_dir.join(&legacy_name);
            if source.exists() {
                move_file(&source, &target)?;
                break;
            }
        }
    }
    Ok(())
}
pub fn ensure_project_dir(video: &Path) -> Result<PathBuf> {
    let dir = project_dir(video);
    fs::create_dir_all(&dir).map_err(|e| io_err(&dir, e))?;
    migrate_legacy_project_files(video, &dir)?;
    if !manifest_path(&dir).exists() {
        let video_file = video
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        save_manifest(&dir, &ProjectManifest::new(video_file))?;
    }
    Ok(dir)
}
pub fn load_transcript(path: &Path) -> Result<Option<TranscriptFile>> {
    load_json(path)
}
pub fn save_transcript(path: &Path, transcript: &TranscriptFile) -> Result<()> {
    save_json(path, transcript)
}
pub fn load_highlights(path: &Path) -> Result<Option<HighlightsFile>> {
    load_json(path)
}
pub fn save_highlights(path: &Path, highlights: &HighlightsFile) -> Result<()> {
    save_json(path, highlights)
}
#[derive(Debug, Clone)]
pub struct ProjectFiles {
    pub dir: PathBuf,
    pub timeline: Option<PathBuf>,
    pub clips: Option<PathBuf>,
}
pub fn resolve_project_files(video: &Path) -> Result<ProjectFiles> {
    let dir = ensure_project_dir(video)?;
    let timeline = timeline_path(&dir);
    let clips = clips_path(&dir);
    Ok(ProjectFiles {
        dir,
        timeline: timeline.exists().then_some(timeline),
        clips: clips.exists().then_some(clips),
    })
}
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
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let data = serde_json::to_vec_pretty(value).map_err(|e| StoreError::Json {
        path: path.to_path_buf(),
        source: e,
    })?;
    atomic_write(path, &data)
}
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
pub fn load_timeline(path: &Path) -> Result<Option<Timeline>> {
    load_json::<Timeline>(path)
}
pub fn save_timeline(path: &Path, timeline: &Timeline) -> Result<()> {
    save_json(path, timeline)
}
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
pub fn assets_dir(dir: &Path) -> PathBuf {
    dir.join("assets")
}
pub fn asset_kind(name: &str) -> crate::model::AssetKind {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => crate::model::AssetKind::Image,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => crate::model::AssetKind::Audio,
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" | "flv" => crate::model::AssetKind::Video,
        _ => crate::model::AssetKind::Other,
    }
}
pub fn list_assets(dir: &Path) -> Result<Vec<crate::model::AssetItem>> {
    let assets = assets_dir(dir);
    if !assets.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(&assets).map_err(|e| io_err(&assets, e))? {
        let entry = entry.map_err(|e| io_err(&assets, e))?;
        let file_type = entry.file_type().map_err(|e| io_err(&assets, e))?;
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let size = entry.metadata().map_err(|e| io_err(&assets, e))?.len();
        out.push(crate::model::AssetItem {
            kind: asset_kind(&name),
            name,
            size,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}
fn asset_dest_name(assets: &Path, name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "asset".into());
    if !assets.join(&base).exists() {
        return base;
    }
    let stem_part = Path::new(&base)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "asset".into());
    let ext = Path::new(&base)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|i| format!("{stem_part}_{i}{ext}"))
        .find(|candidate| !assets.join(candidate).exists())
        .unwrap_or(base)
}
pub fn import_asset(dir: &Path, src: &Path) -> Result<crate::model::AssetItem> {
    if !src.is_file() {
        return Err(StoreError::BadAssetName(src.to_string_lossy().into_owned()));
    }
    let assets = assets_dir(dir);
    fs::create_dir_all(&assets).map_err(|e| io_err(&assets, e))?;
    let src_name = src
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = asset_dest_name(&assets, &src_name);
    let dest = assets.join(&name);
    fs::copy(src, &dest).map_err(|e| io_err(&dest, e))?;
    let size = fs::metadata(&dest).map_err(|e| io_err(&dest, e))?.len();
    Ok(crate::model::AssetItem {
        kind: asset_kind(&name),
        name,
        size,
    })
}
pub fn delete_asset(dir: &Path, name: &str) -> Result<()> {
    let base = Path::new(name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if base != name || name.contains("..") {
        return Err(StoreError::BadAssetName(name.to_string()));
    }
    let path = assets_dir(dir).join(&base);
    if !path.is_file() {
        return Err(StoreError::AssetNotFound(name.to_string()));
    }
    fs::remove_file(&path).map_err(|e| io_err(&path, e))?;
    Ok(())
}
pub fn save_clips(path: &Path, clips: &ClipsFile) -> Result<()> {
    save_json(path, clips)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        HighlightItem, Marker, ProjectManifest, SourceInfo, SourceKind, TrackKind,
        PROJECT_MANIFEST_VERSION,
    };
    fn source() -> SourceInfo {
        SourceInfo {
            kind: SourceKind::Recording,
            video_file: Some("v.mkv".into()),
            stream_started_at: None,
            recording_started_at: None,
        }
    }
    #[test]
    fn assets_import_list_delete() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("v");
        fs::create_dir_all(&project).unwrap();
        let src = dir.path().join("logo.png");
        fs::write(&src, b"img").unwrap();
        let item = import_asset(&project, &src).unwrap();
        assert_eq!(item.name, "logo.png");
        assert_eq!(item.kind, crate::model::AssetKind::Image);
        assert_eq!(item.size, 3);
        let dup = import_asset(&project, &src).unwrap();
        assert_eq!(dup.name, "logo_2.png");
        let list = list_assets(&project).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "logo.png");
        assert!(delete_asset(&project, "../logo.png").is_err());
        delete_asset(&project, "logo.png").unwrap();
        assert!(delete_asset(&project, "logo.png").is_err());
        let list = list_assets(&project).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "logo_2.png");
    }
    #[test]
    fn asset_kind_by_extension() {
        assert_eq!(asset_kind("a.GIF"), crate::model::AssetKind::Image);
        assert_eq!(asset_kind("b.flac"), crate::model::AssetKind::Audio);
        assert_eq!(asset_kind("c.mkv"), crate::model::AssetKind::Video);
        assert_eq!(asset_kind("d.txt"), crate::model::AssetKind::Other);
    }
    #[test]
    fn atomic_write_creates_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        atomic_write(&path, b"{}").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"{}");
        atomic_write(&path, b"[1]").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"[1]");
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
    fn session_json_dir_rules() {
        let video_dir = Path::new("/videos");
        let custom = DataConfig {
            dir: "/custom".into(),
            same_as_records: true,
        };
        assert_eq!(
            session_json_dir(&custom, Some(video_dir)).unwrap(),
            PathBuf::from("/videos")
        );
        let off = DataConfig {
            dir: "/custom".into(),
            same_as_records: false,
        };
        assert_eq!(
            session_json_dir(&off, Some(video_dir)).unwrap(),
            PathBuf::from("/custom")
        );
        assert_eq!(
            session_json_dir(&off, None).unwrap(),
            PathBuf::from("/custom")
        );
        let empty = DataConfig {
            dir: "  ".into(),
            same_as_records: true,
        };
        assert_eq!(
            session_json_dir(&empty, None).unwrap(),
            tracker_dir().unwrap()
        );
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
        let mut disk = load_timeline(&path).unwrap().unwrap();
        disk.add_marker(Marker::new(2.0, "b"));
        save_timeline(&path, &disk).unwrap();
        let merged = save_timeline_merged(&path, &editor, &known).unwrap();
        assert_eq!(merged.markers.len(), 2);
        let reloaded = load_timeline(&path).unwrap().unwrap();
        assert_eq!(reloaded, merged);
    }
    #[test]
    fn resolve_migrates_files_beside_video() {
        let dir = tempfile::tempdir().unwrap();
        let stem = format!("st-test-{}", std::process::id());
        let video = dir.path().join(format!("{stem}.mkv"));
        fs::write(&video, b"").unwrap();
        let mut tl = Timeline::new(source());
        tl.add_marker(Marker::new(0.5, "a"));
        save_json(&dir.path().join(format!("{stem}.json")), &tl).unwrap();
        let files = resolve_project_files(&video).unwrap();
        assert_eq!(files.dir, project_dir(&video));
        assert!(files.timeline.is_some());
        assert!(files.clips.is_none());
        assert!(!dir.path().join(format!("{stem}.json")).exists());
        let migrated = load_timeline(&files.timeline.unwrap()).unwrap().unwrap();
        assert_eq!(migrated.markers.len(), 1);
    }
    #[test]
    fn highlights_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = highlights_path(dir.path());
        let file = HighlightsFile::new(
            vec![HighlightItem {
                start: 1.0,
                end: 2.5,
                score: 0.5,
                reason: "x".into(),
                sources: vec!["dynamics".into()],
            }],
            true,
        );
        save_highlights(&path, &file).unwrap();
        let loaded = load_highlights(&path).unwrap().unwrap();
        assert_eq!(loaded, file);
    }
    #[test]
    fn video_stem_strips_extension() {
        assert_eq!(video_stem(Path::new("/a/b/2025-06-11.mkv")), "2025-06-11");
    }
    #[test]
    fn project_dir_and_file_helpers() {
        let dir = project_dir(Path::new("/videos/stream.mkv"));
        assert_eq!(dir, Path::new("/videos/stream"));
        assert_eq!(
            timeline_path(&dir),
            Path::new("/videos/stream/timeline.json")
        );
        assert_eq!(clips_path(&dir), Path::new("/videos/stream/clips.json"));
        assert_eq!(
            transcript_path(&dir),
            Path::new("/videos/stream/transcript.json")
        );
        assert_eq!(
            highlights_path(&dir),
            Path::new("/videos/stream/highlights.json")
        );
        assert_eq!(
            dynamics_path(&dir),
            Path::new("/videos/stream/dynamics.vdyn")
        );
        assert_eq!(
            manifest_path(&dir),
            Path::new("/videos/stream/project.json")
        );
    }
    #[test]
    fn ensure_project_dir_migrates_legacy_files() {
        let tmp = tempfile::tempdir().unwrap();
        let stem = format!("st-test-{}", std::process::id());
        let video = tmp.path().join(format!("{stem}.mkv"));
        let legacy = [
            (format!("{stem}.json"), TIMELINE_FILE),
            (format!("{stem}.clips.json"), CLIPS_FILE),
            (format!("{stem}.transcript.json"), TRANSCRIPT_FILE),
            (format!("{stem}.highlights.json"), HIGHLIGHTS_FILE),
            (format!("{stem}.vdyn"), DYNAMICS_FILE),
        ];
        for (name, _) in &legacy {
            fs::write(tmp.path().join(name), format!("data:{name}")).unwrap();
        }
        let dir = ensure_project_dir(&video).unwrap();
        for (name, target) in &legacy {
            assert!(dir.join(target).exists(), "{target} migrated");
            assert!(!tmp.path().join(name).exists(), "{name} removed");
        }
        assert_eq!(
            fs::read_to_string(dir.join(TIMELINE_FILE)).unwrap(),
            format!("data:{stem}.json")
        );
        let manifest = load_manifest(&dir).unwrap().unwrap();
        assert_eq!(manifest.version, PROJECT_MANIFEST_VERSION);
        assert_eq!(manifest.video_file, format!("{stem}.mkv"));
        let stamp = fs::read_to_string(manifest_path(&dir)).unwrap();
        ensure_project_dir(&video).unwrap();
        assert_eq!(fs::read_to_string(manifest_path(&dir)).unwrap(), stamp);
    }
    #[test]
    fn migration_keeps_existing_project_files() {
        let tmp = tempfile::tempdir().unwrap();
        let stem = format!("st-test-{}", std::process::id());
        let video = tmp.path().join(format!("{stem}.mkv"));
        fs::write(tmp.path().join(format!("{stem}.json")), "legacy").unwrap();
        let dir = ensure_project_dir(&video).unwrap();
        fs::write(dir.join(TIMELINE_FILE), "project").unwrap();
        fs::write(tmp.path().join(format!("{stem}.json")), "legacy-again").unwrap();
        fs::write(
            tmp.path().join(format!("{stem}.clips.json")),
            "legacy-clips",
        )
        .unwrap();
        ensure_project_dir(&video).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(TIMELINE_FILE)).unwrap(),
            "project"
        );
        assert_eq!(
            fs::read_to_string(dir.join(CLIPS_FILE)).unwrap(),
            "legacy-clips"
        );
        assert!(tmp.path().join(format!("{stem}.json")).exists());
    }
    #[test]
    fn transcript_path_for_timeline_project_and_legacy() {
        assert_eq!(
            transcript_path_for_timeline(Path::new("/videos/stream/timeline.json")),
            Path::new("/videos/stream/transcript.json")
        );
        assert_eq!(
            transcript_path_for_timeline(Path::new("/videos/stream.json")),
            Path::new("/videos/stream.transcript.json")
        );
    }
    #[test]
    fn manifest_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = ProjectManifest::new("v.mkv");
        save_manifest(tmp.path(), &manifest).unwrap();
        assert_eq!(load_manifest(tmp.path()).unwrap(), Some(manifest));
    }
    #[test]
    fn tracks_paths_and_create() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(tracks_path(tmp.path()), tmp.path().join("tracks.json"));
        let tracks = load_tracks_or_create(tmp.path(), "v.mkv").unwrap();
        assert_eq!(tracks.tracks.len(), 1);
        assert_eq!(tracks.tracks[0].kind, TrackKind::Video);
        assert_eq!(tracks.tracks[0].file, "v.mkv");
        let again = load_tracks_or_create(tmp.path(), "other.mkv").unwrap();
        assert_eq!(again.tracks[0].id, tracks.tracks[0].id);
        let id = tracks.tracks[0].id;
        assert_eq!(
            track_cache_path(tmp.path(), &id, "vdyn"),
            tmp.path().join(format!("track-cache/{id}.vdyn"))
        );
    }
}
