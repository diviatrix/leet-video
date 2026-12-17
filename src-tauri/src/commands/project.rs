use crate::commands::tracks::track_media;
use crate::*;

#[derive(Serialize, Clone)]
pub struct ProjectDto {
    pub video_path: Option<String>,
    pub timeline_path: String,
    pub timeline: Option<Timeline>,
    pub clips_path: String,
    pub clips: Option<ClipsFile>,
    pub project_dir: String,
    pub tracks_path: String,
    pub tracks: st_core::TracksFile,
    pub known_marker_ids: Vec<Uuid>,
}
#[tauri::command]
pub fn load_project(path: String) -> Result<ProjectDto, AppError> {
    let p = PathBuf::from(&path);
    let is_json = p
        .extension()
        .map(|e| e.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    if is_json {
        return load_json_project(&p);
    }
    load_video_project(&p)
}

fn load_video_project(video: &Path) -> Result<ProjectDto, AppError> {
    let files = resolve_project_files(video).map_err(err)?;
    let timeline_path = files
        .timeline
        .clone()
        .unwrap_or_else(|| st_core::timeline_path(&files.dir));
    let clips_path = files
        .clips
        .clone()
        .unwrap_or_else(|| st_core::clips_path(&files.dir));
    let timeline = st_core::load_timeline(&timeline_path).map_err(err)?;
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    let video_file = video
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tracks_path = st_core::tracks_path(&files.dir);
    let tracks = st_core::load_tracks_or_create(&files.dir, &video_file).map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: Some(video.to_string_lossy().into_owned()),
        timeline_path: timeline_path.to_string_lossy().into_owned(),
        timeline,
        clips_path: clips_path.to_string_lossy().into_owned(),
        clips,
        project_dir: files.dir.to_string_lossy().into_owned(),
        tracks_path: tracks_path.to_string_lossy().into_owned(),
        tracks,
    })
}

fn load_json_project(p: &Path) -> Result<ProjectDto, AppError> {
    let dir = p
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let project = load_project_file(&dir)?;
    let timeline_path = st_core::timeline_path(&dir);
    let timeline = st_core::load_timeline(&timeline_path).map_err(err)?;
    let video = project.imports.iter().find_map(|record| {
        if record.kind != st_core::ImportKind::Video {
            return None;
        }
        let path = media_source_path(&dir, record);
        path.is_file().then_some(path)
    });
    if let Some(video) = video {
        return load_video_project(&video);
    }
    let clips_path = st_core::clips_path(&dir);
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    let tracks_path = st_core::tracks_path(&dir);
    let tracks = st_core::load_tracks_or_create(&dir, "").map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: None,
        timeline_path: timeline_path.to_string_lossy().into_owned(),
        timeline,
        clips_path: clips_path.to_string_lossy().into_owned(),
        clips,
        project_dir: dir.to_string_lossy().into_owned(),
        tracks_path: tracks_path.to_string_lossy().into_owned(),
        tracks,
    })
}

#[tauri::command]
pub fn save_timeline_file(
    path: String,
    timeline: Timeline,
    known_marker_ids: Vec<Uuid>,
) -> Result<Timeline, AppError> {
    let known: HashSet<Uuid> = known_marker_ids.into_iter().collect();
    save_timeline_merged(Path::new(&path), &timeline, &known).map_err(err)
}

#[tauri::command]
pub fn load_timeline_file(path: String) -> Result<Option<Timeline>, AppError> {
    st_core::load_timeline(Path::new(&path)).map_err(err)
}

#[tauri::command]
pub fn save_clips_file(path: String, clips: ClipsFile) -> Result<(), AppError> {
    st_core::save_clips(Path::new(&path), &clips).map_err(err)
}

fn project_archive_name(video: &Path) -> String {
    format!("{}-project.tar.gz", video_stem(video))
}

fn project_archive_dest(video: &Path) -> Result<PathBuf, AppError> {
    video
        .parent()
        .map(|p| p.join(project_archive_name(video)))
        .ok_or_else(|| AppError::from("video has no parent folder"))
}

#[tauri::command]
pub fn export_project_to(
    project_dir: String,
    video_path: String,
    dest: String,
) -> Result<String, AppError> {
    let dir = PathBuf::from(&project_dir);
    let video = PathBuf::from(&video_path);
    let dest = if dest.is_empty() {
        project_archive_dest(&video)?
    } else {
        PathBuf::from(&dest)
    };
    write_project_archive(&dir, &video, &dest)?;
    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn export_project(
    project_dir: String,
    video_path: String,
) -> Result<Option<String>, AppError> {
    let dir = PathBuf::from(&project_dir);
    let video = PathBuf::from(&video_path);
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export project")
        .set_file_name(project_archive_name(&video))
        .add_filter("Project archive", &["tar.gz", "tgz"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let dest = file.path().to_path_buf();
    write_project_archive(&dir, &video, &dest)?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn project_save(project_dir: String, video_path: String) -> Result<String, AppError> {
    let dir = PathBuf::from(&project_dir);
    let video = PathBuf::from(&video_path);
    let dest = project_archive_dest(&video)?;
    write_project_archive(&dir, &video, &dest)?;
    Ok(dest.to_string_lossy().into_owned())
}

fn write_project_archive(dir: &Path, video: &Path, dest: &Path) -> Result<(), AppError> {
    let video_name = video
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        std::fs::File::create(dest).map_err(err)?,
        flate2::Compression::fast(),
    ));
    builder
        .append_path_with_name(video, &video_name)
        .map_err(err)?;
    let mut archived: Vec<String> = vec![video_name.clone()];
    let tracks = st_core::load_tracks(dir).ok().flatten();
    if let Some(tracks) = &tracks {
        for track in tracks.tracks.iter().skip(1) {
            if track.file.trim().is_empty() {
                continue;
            }
            let media = track_media(dir, &track.file);
            if !media.exists() {
                continue;
            }
            let base = media
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            if base.is_empty() || archived.contains(&base) {
                continue;
            }
            builder.append_path_with_name(&media, &base).map_err(err)?;
            archived.push(base);
        }
    }
    for name in [
        st_core::PROJECT_MANIFEST_FILE,
        st_core::TIMELINE_FILE,
        st_core::CLIPS_FILE,
        st_core::TRANSCRIPT_FILE,
        st_core::HIGHLIGHTS_FILE,
    ] {
        let path = dir.join(name);
        if path.exists() {
            builder
                .append_path_with_name(&path, format!("{stem_name}/{name}"))
                .map_err(err)?;
        }
    }
    let assets = st_core::assets_dir(dir);
    if assets.is_dir() {
        for entry in std::fs::read_dir(&assets).map_err(err)? {
            let entry = entry.map_err(err)?;
            if !entry.file_type().map_err(err)?.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            builder
                .append_path_with_name(entry.path(), format!("{stem_name}/assets/{name}"))
                .map_err(err)?;
        }
    }
    if let Some(mut tracks) = tracks {
        for track in &mut tracks.tracks {
            if !track.file.trim().is_empty() {
                track.file = Path::new(&track.file)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| track.file.clone());
            }
        }
        let data = serde_json::to_vec_pretty(&tracks).map_err(err)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        builder
            .append_data(
                &mut header,
                format!("{stem_name}/tracks.json"),
                data.as_slice(),
            )
            .map_err(err)?;
    }
    builder.into_inner().map_err(err)?.finish().map_err(err)?;
    Ok(())
}

fn extract_project(archive: &Path, target: &Path) -> Result<String, AppError> {
    let file = std::fs::File::open(archive).map_err(err)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let mut stem_name: Option<String> = None;
    for entry in tar.entries().map_err(err)? {
        let mut entry = entry.map_err(err)?;
        let path = entry.path().map_err(err)?.into_owned();
        let mut parts = path.components();
        let first = parts
            .next()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_default();
        let second = parts.next();
        if parts.next().is_none()
            && second
                .map(|c| c.as_os_str() == std::ffi::OsStr::new(st_core::PROJECT_MANIFEST_FILE))
                .unwrap_or(false)
        {
            stem_name = Some(first);
        }
        entry.unpack_in(target).map_err(err)?;
    }
    let stem_name = stem_name.ok_or_else(|| "project.json not found in the archive".to_string())?;
    let project = load_project_file(&target.join(&stem_name))?;
    let video_name = project
        .imports
        .iter()
        .find(|record| record.kind == st_core::ImportKind::Video)
        .and_then(|record| Path::new(&record.origin).file_name())
        .ok_or_else(|| "the project has no video import".to_string())?;
    let video = target.join(video_name);
    if !video.exists() {
        return Err(format!("video file not found in the archive: {}", video.display()).into());
    }
    Ok(video.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn import_project() -> Result<Option<String>, AppError> {
    let Some(archive) = rfd::AsyncFileDialog::new()
        .set_title("Import project")
        .add_filter("Project archive", &["tar.gz", "tgz"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let Some(target) = rfd::AsyncFileDialog::new()
        .set_title("Import into folder")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let archive_path = archive.path().to_path_buf();
    let target_dir = target.path().to_path_buf();
    let video = tokio::task::spawn_blocking(move || extract_project(&archive_path, &target_dir))
        .await
        .map_err(err)??;
    Ok(Some(video))
}

#[derive(Serialize, Clone)]
pub struct MediaImportDto {
    pub import: st_core::ImportRecord,
    pub meta: st_core::MediaFile,
}

#[derive(Serialize, Clone)]
pub struct DataProposal {
    pub id: Uuid,
    pub path: String,
    pub kind: st_core::ImportKind,
}

pub(crate) fn load_project_file(dir: &Path) -> Result<st_core::ProjectFile, AppError> {
    let manifest = st_core::manifest_path(dir);
    if !manifest.exists() {
        return Err(AppError::from(format!(
            "project.json not found in {}",
            dir.display()
        )));
    }
    let json = std::fs::read_to_string(&manifest).map_err(err)?;
    st_core::ProjectFile::from_json(&json).map_err(|e| AppError::from(format!("project.json: {e}")))
}

pub(crate) fn media_import(
    file: &st_core::ProjectFile,
    id: Uuid,
) -> Result<&st_core::ImportRecord, AppError> {
    let record = file
        .imports
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| AppError::from(format!("import {id} not found in project.json")))?;
    if !record.kind.is_media() {
        return Err(AppError::from(format!("import {id} is not a media import")));
    }
    Ok(record)
}

fn media_kind(source: &str) -> Result<st_core::ImportKind, AppError> {
    match st_core::asset_kind(source) {
        st_core::AssetKind::Video => Ok(st_core::ImportKind::Video),
        st_core::AssetKind::Audio => Ok(st_core::ImportKind::Audio),
        st_core::AssetKind::Image => Ok(st_core::ImportKind::Image),
        st_core::AssetKind::Other => Err(AppError::from(format!(
            "unsupported media type: {source} (expected video, audio or image)"
        ))),
    }
}

fn is_data_candidate(stem: &str, name: &str) -> bool {
    name.starts_with(&format!("{stem}.")) && name.ends_with(".json")
}

#[tauri::command]
pub fn project_create(path: String, name: String) -> Result<st_core::ProjectFile, AppError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::from("project name must not be empty"));
    }
    let dir = PathBuf::from(&path);
    let manifest = st_core::manifest_path(&dir);
    if manifest.exists() {
        return Err(AppError::from(format!(
            "project already exists: {}",
            manifest.display()
        )));
    }
    std::fs::create_dir_all(&dir).map_err(err)?;
    let file = st_core::ProjectFile::new(name);
    st_core::save_json(&manifest, &file).map_err(err)?;
    Ok(file)
}

#[tauri::command]
pub fn project_open_or_create(
    path: String,
    name: String,
) -> Result<st_core::ProjectFile, AppError> {
    let dir = PathBuf::from(&path);
    if st_core::manifest_path(&dir).exists() {
        project_open(path)
    } else {
        project_create(path, name)
    }
}

#[tauri::command]
pub fn project_rename(path: String, name: String) -> Result<st_core::ProjectFile, AppError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::from("project name must not be empty"));
    }
    let dir = PathBuf::from(path);
    let mut file = load_project_file(&dir)?;
    file.name = name;
    st_core::save_json(&st_core::manifest_path(&dir), &file).map_err(err)?;
    Ok(file)
}

#[tauri::command]
pub fn project_open(path: String) -> Result<st_core::ProjectFile, AppError> {
    let mut dir = PathBuf::from(&path);
    if dir
        .file_name()
        .map(|name| name == st_core::PROJECT_MANIFEST_FILE)
        .unwrap_or(false)
    {
        dir.pop();
    }
    load_project_file(&dir)
}

#[tauri::command]
pub async fn import_media(project_dir: String, source: String) -> Result<MediaImportDto, AppError> {
    let dir = PathBuf::from(&project_dir);
    let mut file = load_project_file(&dir)?;
    let source_path = PathBuf::from(&source);
    if !source_path.is_file() {
        return Err(AppError::from(format!("media file not found: {source}")));
    }
    let kind = media_kind(&source)?;
    let (duration, has_audio) = if kind == st_core::ImportKind::Image {
        (0.0, false)
    } else {
        let ffprobe = st_export::find_ffprobe().map_err(err)?;
        let duration = st_export::probe_duration(&ffprobe, &source_path)
            .await
            .map_err(err)?;
        let has_audio = st_export::probe_has_audio(&ffprobe, &source_path)
            .await
            .map_err(err)?;
        (duration, has_audio)
    };
    let id = Uuid::new_v4();
    let meta = st_core::MediaFile::new(duration, has_audio);
    st_core::save_json(&dir.join(st_core::data_rel_path(&id)), &meta).map_err(err)?;
    let record = st_core::ImportRecord {
        id,
        kind,
        origin: source,
        snapshot: None,
        data: st_core::data_rel_path(&id),
        parent: None,
    };
    file.add_import(record.clone()).map_err(err)?;
    st_core::save_json(&st_core::manifest_path(&dir), &file).map_err(err)?;
    Ok(MediaImportDto {
        import: record,
        meta,
    })
}

#[tauri::command]
pub fn import_data(
    project_dir: String,
    media_id: Uuid,
    path: Option<String>,
    json: Option<String>,
) -> Result<st_core::ImportRecord, AppError> {
    let dir = PathBuf::from(&project_dir);
    let mut file = load_project_file(&dir)?;
    media_import(&file, media_id)?;
    let id = Uuid::new_v4();
    let path = path.filter(|s| !s.is_empty());
    let json = json.filter(|s| !s.is_empty());
    let (origin, content) = match (path, json) {
        (Some(source), None) => {
            let content = std::fs::read_to_string(&source)
                .map_err(|e| AppError::from(format!("data file {source}: {e}")))?;
            (source, content)
        }
        (None, Some(content)) => (st_core::data_rel_path(&id), content),
        _ => return Err(AppError::from("specify either a file path or JSON content")),
    };
    let (kind, data) = st_core::DataFile::detect(&content).map_err(err)?;
    data.validate().map_err(err)?;
    let record = st_core::ImportRecord {
        id,
        kind,
        origin,
        snapshot: None,
        data: st_core::data_rel_path(&id),
        parent: Some(media_id),
    };
    file.add_import(record.clone()).map_err(err)?;
    st_core::atomic_write(&dir.join(st_core::data_rel_path(&id)), content.as_bytes())
        .map_err(err)?;
    st_core::save_json(&st_core::manifest_path(&dir), &file).map_err(err)?;
    Ok(record)
}

#[tauri::command]
pub fn discover_data(project_dir: String, media_id: Uuid) -> Result<Vec<DataProposal>, AppError> {
    let dir = PathBuf::from(&project_dir);
    let file = load_project_file(&dir)?;
    let media = media_import(&file, media_id)?;
    let origin = PathBuf::from(&media.origin);
    let stem = st_core::video_stem(&origin);
    let folder = origin
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    if !folder.is_dir() {
        return Err(AppError::from(format!(
            "media folder not found: {}",
            folder.display()
        )));
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&folder).map_err(err)? {
        let entry = entry.map_err(err)?;
        if !entry.file_type().map_err(err)?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_data_candidate(&stem, &name) {
            names.push(name);
        }
    }
    names.sort();
    let mut proposals = Vec::new();
    for name in names {
        let path = folder.join(&name);
        let full = path.to_string_lossy().into_owned();
        if file.imports.iter().any(|i| i.origin == full) {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok((kind, _)) = st_core::DataFile::detect(&content) else {
            continue;
        };
        proposals.push(DataProposal {
            id: Uuid::new_v4(),
            path: full,
            kind,
        });
    }
    Ok(proposals)
}

pub(crate) fn read_timeline(dir: &Path) -> Result<Option<st_core::TimelineFile>, AppError> {
    let path = st_core::timeline_path(dir);
    if !path.exists() {
        return Ok(None);
    }
    let json = std::fs::read_to_string(&path).map_err(err)?;
    let timeline = st_core::TimelineFile::from_json(&json)
        .map_err(|e| AppError::from(format!("timeline.json: {e}")))?;
    Ok(Some(timeline))
}

pub(crate) fn write_timeline(dir: &Path, timeline: &st_core::TimelineFile) -> Result<(), AppError> {
    timeline
        .validate()
        .map_err(|e| AppError::from(format!("timeline.json: {e}")))?;
    st_core::save_json(&st_core::timeline_path(dir), timeline).map_err(err)
}

fn edit_timeline<F>(dir: &Path, edit: F) -> Result<st_core::TimelineFile, AppError>
where
    F: FnOnce(&mut st_core::TimelineFile) -> Result<(), st_core::TimelineError>,
{
    let mut timeline = read_timeline(dir)?.unwrap_or_default();
    edit(&mut timeline).map_err(|e| AppError::from(e.to_string()))?;
    write_timeline(dir, &timeline)?;
    Ok(timeline)
}

#[tauri::command]
pub fn timeline_load(project_dir: String) -> Result<Option<st_core::TimelineFile>, AppError> {
    read_timeline(&PathBuf::from(&project_dir))
}

#[tauri::command]
pub fn timeline_save(project_dir: String, timeline: st_core::TimelineFile) -> Result<(), AppError> {
    write_timeline(&PathBuf::from(&project_dir), &timeline)
}

pub(crate) fn read_media_file(
    dir: &Path,
    record: &st_core::ImportRecord,
) -> Result<st_core::MediaFile, AppError> {
    let meta_path = dir.join(&record.data);
    let meta_json = std::fs::read_to_string(&meta_path).map_err(|e| {
        AppError::from(format!(
            "import {}: media working file {}: {e}",
            record.id,
            meta_path.display()
        ))
    })?;
    st_core::MediaFile::from_json(&meta_json).map_err(|e| {
        AppError::from(format!(
            "import {}: media working file {}: {e}",
            record.id,
            meta_path.display()
        ))
    })
}

#[tauri::command]
pub fn clip_create(
    project_dir: String,
    import_id: Uuid,
    start: f64,
) -> Result<st_core::TimelineFile, AppError> {
    let dir = PathBuf::from(&project_dir);
    let file = load_project_file(&dir)?;
    let record = media_import(&file, import_id)?;
    let meta = read_media_file(&dir, record)?;
    edit_timeline(&dir, |timeline| {
        timeline
            .create_clip(record, meta.duration, start)
            .map(|_| ())
    })
}

#[tauri::command]
pub fn clip_move(
    project_dir: String,
    clip_id: Uuid,
    start: f64,
) -> Result<st_core::TimelineFile, AppError> {
    edit_timeline(&PathBuf::from(&project_dir), |timeline| {
        timeline.move_clip(clip_id, start)
    })
}

#[tauri::command]
pub fn clip_set_window(
    project_dir: String,
    clip_id: Uuid,
    start: f64,
    r#in: f64,
    r#out: f64,
) -> Result<st_core::TimelineFile, AppError> {
    let dir = PathBuf::from(&project_dir);
    let timeline = read_timeline(&dir)?.unwrap_or_default();
    let import_id = timeline
        .clip(clip_id)
        .map_err(|e| AppError::from(e.to_string()))?
        .import
        .ok_or_else(|| AppError::from(st_core::TimelineError::ClipText(clip_id).to_string()))?;
    let file = load_project_file(&dir)?;
    let record = media_import(&file, import_id)?;
    let meta = read_media_file(&dir, record)?;
    edit_timeline(&dir, |timeline| {
        timeline.set_window(clip_id, start, r#in, r#out, meta.duration)
    })
}

#[tauri::command]
pub fn clip_patch(
    project_dir: String,
    clip_id: Uuid,
    patch: st_core::ClipPatch,
) -> Result<st_core::TimelineFile, AppError> {
    edit_timeline(&PathBuf::from(&project_dir), |timeline| {
        timeline.patch_clip(clip_id, patch)
    })
}

#[tauri::command]
pub fn clip_delete(project_dir: String, clip_id: Uuid) -> Result<st_core::TimelineFile, AppError> {
    edit_timeline(&PathBuf::from(&project_dir), |timeline| {
        timeline.delete_clip(clip_id)
    })
}

#[tauri::command]
pub fn clip_split(
    project_dir: String,
    clip_id: Uuid,
    at: f64,
    suffix: Option<String>,
) -> Result<st_core::TimelineFile, AppError> {
    let suffix = suffix.unwrap_or_else(|| "part 2".to_string());
    edit_timeline(&PathBuf::from(&project_dir), |timeline| {
        timeline.split_clip(clip_id, at, &suffix).map(|_| ())
    })
}

#[tauri::command]
pub fn clip_remove_range(
    project_dir: String,
    start: f64,
    end: f64,
) -> Result<st_core::TimelineFile, AppError> {
    edit_timeline(&PathBuf::from(&project_dir), |timeline| {
        timeline.remove_range(start, end)
    })
}

#[derive(Serialize, Clone)]
pub struct SubsGenerateDto {
    pub timeline: st_core::TimelineFile,
    pub created_track_ids: Vec<Uuid>,
    pub conflicts: Vec<String>,
}

fn transcript_import(
    file: &st_core::ProjectFile,
    media_id: Uuid,
) -> Result<&st_core::ImportRecord, AppError> {
    file.imports
        .iter()
        .find(|i| i.parent == Some(media_id) && i.kind == st_core::ImportKind::Transcript)
        .ok_or_else(|| AppError::from(format!("media {media_id}: no linked transcript")))
}

#[tauri::command]
pub fn subs_generate(
    project_dir: String,
    clip_ids: Vec<Uuid>,
    mode: Option<String>,
) -> Result<SubsGenerateDto, AppError> {
    let mode = match mode.as_deref() {
        None | Some("") | Some("null") => None,
        Some("replace") => Some(st_core::SubsMode::Replace),
        Some("append") => Some(st_core::SubsMode::Append),
        Some(other) => {
            return Err(AppError::from(format!(
                "unknown subs mode: {other} (expected replace or append)"
            )))
        }
    };
    let dir = PathBuf::from(&project_dir);
    let file = load_project_file(&dir)?;
    let mut timeline = read_timeline(&dir)?.unwrap_or_default();
    let ids: Vec<Uuid> = if clip_ids.is_empty() {
        timeline
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .filter(|c| {
                c.import
                    .map(|import| {
                        file.imports.iter().any(|i| {
                            i.parent == Some(import) && i.kind == st_core::ImportKind::Transcript
                        })
                    })
                    .unwrap_or(false)
            })
            .map(|c| c.id)
            .collect()
    } else {
        clip_ids.clone()
    };
    if ids.is_empty() {
        return Err(AppError::from("no clips with a linked transcript"));
    }
    let mut targets = Vec::new();
    for id in ids {
        let clip = timeline
            .clip(id)
            .map_err(|e| AppError::from(e.to_string()))?;
        let import = clip
            .import
            .ok_or_else(|| AppError::from(format!("clip {id}: no media import")))?;
        let record = transcript_import(&file, import)?.clone();
        let data = st_core::load_transcript(&dir.join(&record.data))
            .map_err(err)?
            .ok_or_else(|| AppError::from(format!("transcript data missing: {}", record.data)))?;
        targets.push((id, record.id, data.segments));
    }
    let mut conflicts: Vec<String> = Vec::new();
    for (id, _, _) in &targets {
        let name = st_core::TimelineFile::subs_track_name(
            timeline
                .clip(*id)
                .map_err(|e| AppError::from(e.to_string()))?,
        );
        let exists = timeline
            .tracks
            .iter()
            .any(|t| t.kind == st_core::TimelineTrackKind::Video && t.name == name);
        if exists && !conflicts.contains(&name) {
            conflicts.push(name);
        }
    }
    if !conflicts.is_empty() && mode.is_none() {
        return Ok(SubsGenerateDto {
            timeline,
            created_track_ids: Vec::new(),
            conflicts,
        });
    }
    let existing: HashSet<Uuid> = timeline.tracks.iter().map(|t| t.id).collect();
    let mut created_track_ids = Vec::new();
    let mut touched: Vec<String> = Vec::new();
    for (id, transcript_import_id, segments) in targets {
        let name = st_core::TimelineFile::subs_track_name(
            timeline
                .clip(id)
                .map_err(|e| AppError::from(e.to_string()))?,
        );
        let effective = if touched.contains(&name) {
            Some(st_core::SubsMode::Append)
        } else {
            touched.push(name);
            mode
        };
        let track_id = timeline
            .generate_subs(id, transcript_import_id, &segments, effective)
            .map_err(|e| AppError::from(e.to_string()))?;
        if !existing.contains(&track_id) && !created_track_ids.contains(&track_id) {
            created_track_ids.push(track_id);
        }
    }
    write_timeline(&dir, &timeline)?;
    Ok(SubsGenerateDto {
        timeline,
        created_track_ids,
        conflicts: Vec::new(),
    })
}

#[derive(Serialize, Clone)]
pub struct ClipExtractAudioDto {
    pub timeline: st_core::TimelineFile,
    pub import: st_core::ImportRecord,
}

pub(crate) fn media_source_path(dir: &Path, record: &st_core::ImportRecord) -> PathBuf {
    match &record.snapshot {
        Some(rel) => dir.join(rel),
        None => PathBuf::from(&record.origin),
    }
}

#[tauri::command]
pub async fn clip_extract_audio(
    app: AppHandle,
    project_dir: String,
    clip_id: Uuid,
) -> Result<ClipExtractAudioDto, AppError> {
    let dir = PathBuf::from(&project_dir);
    let timeline = read_timeline(&dir)?.unwrap_or_default();
    let clip = timeline
        .clip(clip_id)
        .map_err(|e| AppError::from(e.to_string()))?
        .clone();
    if clip.kind != st_core::ClipKind::Video {
        return Err(AppError::from(
            st_core::TimelineError::ClipExtractAudio(clip_id).to_string(),
        ));
    }
    let import_id = clip
        .import
        .ok_or_else(|| AppError::from(st_core::TimelineError::ClipImport(clip_id).to_string()))?;
    let mut file = load_project_file(&dir)?;
    let record = media_import(&file, import_id)?;
    let meta = read_media_file(&dir, record)?;
    if !meta.has_audio {
        return Err(AppError::from(format!(
            "import {import_id}: media has no audio stream"
        )));
    }
    let media = media_source_path(&dir, record);
    if !media.is_file() {
        return Err(AppError::from(format!(
            "media file not found: {}",
            media.display()
        )));
    }
    commands::render::ensure_ffmpeg(&app).await?;
    let ffmpeg = st_export::find_ffmpeg().map_err(err)?;
    let id = Uuid::new_v4();
    let rel = st_core::snapshot_rel_path(&id, "audio.m4a");
    let dest = dir.join(&rel);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let out = tokio::process::Command::from(st_core::process::tool_command(&ffmpeg))
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-ss")
        .arg(format!("{:.3}", clip.in_point.unwrap_or_default()))
        .arg("-i")
        .arg(&media)
        .arg("-t")
        .arg(format!("{:.3}", clip.duration()))
        .arg("-vn")
        .arg("-c:a")
        .arg("aac")
        .arg(&dest)
        .output()
        .await
        .map_err(err)?;
    if !out.status.success() {
        return Err(AppError::from(format!(
            "ffmpeg failed: {}",
            st_core::process::stderr_tail(&out)
        )));
    }
    let import = st_core::ImportRecord {
        id,
        kind: st_core::ImportKind::Audio,
        origin: dest.to_string_lossy().into_owned(),
        snapshot: None,
        data: st_core::data_rel_path(&id),
        parent: Some(import_id),
    };
    let audio_meta = st_core::MediaFile::new(clip.duration(), true);
    st_core::save_json(&dir.join(st_core::data_rel_path(&id)), &audio_meta).map_err(err)?;
    file.add_import(import.clone()).map_err(err)?;
    st_core::save_json(&st_core::manifest_path(&dir), &file).map_err(err)?;
    let timeline = edit_timeline(&dir, |timeline| {
        timeline.extract_clip_audio(clip_id, &import).map(|_| ())
    })?;
    Ok(ClipExtractAudioDto { timeline, import })
}

#[tauri::command]
pub fn copy_to_project(
    project_dir: String,
    import_id: Uuid,
) -> Result<st_core::ImportRecord, AppError> {
    let dir = PathBuf::from(&project_dir);
    let mut file = load_project_file(&dir)?;
    let record = file
        .imports
        .iter_mut()
        .find(|i| i.id == import_id)
        .ok_or_else(|| AppError::from(format!("import {import_id} not found in project.json")))?;
    if !record.kind.is_media() {
        return Err(AppError::from(format!(
            "import {import_id} is not a media import"
        )));
    }
    if let Some(snapshot) = &record.snapshot {
        return Err(AppError::from(format!(
            "import {import_id} is already copied to {snapshot}"
        )));
    }
    let origin = PathBuf::from(&record.origin);
    if !origin.is_file() {
        return Err(AppError::from(format!(
            "origin not found: {}",
            record.origin
        )));
    }
    let rel = st_core::snapshot_rel_path(&record.id, &record.origin);
    let dest = dir.join(&rel);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    std::fs::copy(&origin, &dest).map_err(err)?;
    record.snapshot = Some(rel);
    let updated = record.clone();
    st_core::save_json(&st_core::manifest_path(&dir), &file).map_err(err)?;
    Ok(updated)
}

#[tauri::command]
pub fn load_import_data(project_dir: String, id: Uuid) -> Result<serde_json::Value, AppError> {
    let dir = PathBuf::from(&project_dir);
    let file = load_project_file(&dir)?;
    let record = file
        .imports
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| AppError::from(format!("import {id} not found in project.json")))?;
    let path = dir.join(&record.data);
    let json = std::fs::read_to_string(&path)
        .map_err(|e| AppError::from(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&json).map_err(|e| AppError::from(format!("{}: {e}", path.display())))
}

#[cfg(test)]
pub(crate) fn wp6_project_dir() -> (PathBuf, Uuid, Uuid) {
    let dir = std::env::temp_dir().join(format!("st-wp6-{}", Uuid::new_v4()));
    std::fs::create_dir_all(dir.join(st_core::DATA_DIR)).unwrap();
    let media = Uuid::new_v4();
    let transcript = Uuid::new_v4();
    let mut file = st_core::ProjectFile::new("t");
    file.add_import(st_core::ImportRecord {
        id: media,
        kind: st_core::ImportKind::Video,
        origin: "/o/stream.mkv".into(),
        snapshot: None,
        data: st_core::data_rel_path(&media),
        parent: None,
    })
    .unwrap();
    file.add_import(st_core::ImportRecord {
        id: transcript,
        kind: st_core::ImportKind::Transcript,
        origin: st_core::data_rel_path(&transcript),
        snapshot: None,
        data: st_core::data_rel_path(&transcript),
        parent: Some(media),
    })
    .unwrap();
    st_core::save_json(&st_core::manifest_path(&dir), &file).unwrap();
    std::fs::write(
        dir.join(st_core::data_rel_path(&transcript)),
        r#"{"version":2,"lang":"en","transcribed_secs":0.0,"finished":true,"segments":[{"start":52.0,"end":55.0,"text":"hello"},{"start":60.0,"end":64.0,"text":"world"}]}"#,
    )
    .unwrap();
    (dir, media, transcript)
}

#[cfg(test)]
pub(crate) fn wp6_record(media: Uuid) -> st_core::ImportRecord {
    st_core::ImportRecord {
        id: media,
        kind: st_core::ImportKind::Video,
        origin: "/o/stream.mkv".into(),
        snapshot: None,
        data: st_core::data_rel_path(&media),
        parent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_candidate_naming_patterns() {
        assert!(is_data_candidate("stream", "stream.json"));
        assert!(is_data_candidate("stream", "stream.transcript.json"));
        assert!(is_data_candidate("stream", "stream.highlights.json"));
        assert!(!is_data_candidate("stream", "stream.mkv"));
        assert!(!is_data_candidate("stream", "streamX.json"));
        assert!(!is_data_candidate("stream", "other.json"));
        assert!(!is_data_candidate("stream", "stream.json.bak"));
    }

    #[test]
    fn media_kind_maps_asset_extensions() {
        assert_eq!(
            media_kind("/v/stream.mkv").unwrap(),
            st_core::ImportKind::Video
        );
        assert_eq!(
            media_kind("/v/voice.flac").unwrap(),
            st_core::ImportKind::Audio
        );
        assert_eq!(
            media_kind("/v/shot.png").unwrap(),
            st_core::ImportKind::Image
        );
        assert!(media_kind("/v/notes.txt").is_err());
    }

    #[test]
    fn video_editor_project_is_created_reused_and_renamable() {
        let dir = std::env::temp_dir().join(format!("st-editor-project-{}", Uuid::new_v4()));
        let path = dir.to_string_lossy().into_owned();
        let created = project_open_or_create(path.clone(), "video".into()).unwrap();
        let opened = project_open_or_create(path.clone(), "ignored".into()).unwrap();
        assert_eq!(created, opened);
        let renamed = project_rename(path.clone(), "renamed".into()).unwrap();
        assert_eq!(renamed.name, "renamed");
        assert_eq!(project_open(path).unwrap(), renamed);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn load_import_data_reads_data_file() {
        let dir = std::env::temp_dir().join(format!("st-load-import-data-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join(st_core::DATA_DIR)).unwrap();
        let media = Uuid::new_v4();
        let id = Uuid::new_v4();
        let mut file = st_core::ProjectFile::new("t");
        file.add_import(st_core::ImportRecord {
            id: media,
            kind: st_core::ImportKind::Video,
            origin: "/o/t.mkv".into(),
            snapshot: None,
            data: st_core::data_rel_path(&media),
            parent: None,
        })
        .unwrap();
        file.add_import(st_core::ImportRecord {
            id,
            kind: st_core::ImportKind::Tracking,
            origin: "/o/t.json".into(),
            snapshot: None,
            data: st_core::data_rel_path(&id),
            parent: Some(media),
        })
        .unwrap();
        st_core::save_json(&st_core::manifest_path(&dir), &file).unwrap();
        std::fs::write(
            dir.join(st_core::data_rel_path(&id)),
            "{\"version\":2,\"markers\":[]}",
        )
        .unwrap();
        let value = load_import_data(dir.to_string_lossy().into_owned(), id).unwrap();
        assert_eq!(value["version"], 2);
        assert!(load_import_data(dir.to_string_lossy().into_owned(), Uuid::new_v4()).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn subs_generate_creates_confirms_and_appends() {
        let (dir, media, transcript) = wp6_project_dir();
        let d = dir.to_string_lossy().into_owned();
        let mut timeline = st_core::TimelineFile::new();
        let clip_id = timeline
            .create_clip(&wp6_record(media), 150.0, 100.0)
            .unwrap();
        timeline
            .set_window(clip_id, 100.0, 50.0, 150.0, 150.0)
            .unwrap();
        st_core::save_json(&st_core::timeline_path(&dir), &timeline).unwrap();
        let dto = subs_generate(d.clone(), Vec::new(), Some(String::new())).unwrap();
        assert!(dto.conflicts.is_empty());
        assert_eq!(dto.created_track_ids.len(), 1);
        assert_eq!(dto.timeline.tracks.len(), 2);
        let subs = &dto.timeline.tracks[0];
        assert_eq!(subs.name, "stream.mkv + subs");
        assert_eq!(dto.timeline.tracks[1].clips[0].id, clip_id);
        assert_eq!(subs.clips.len(), 2);
        assert_eq!(subs.clips[0].text.as_deref(), Some("hello"));
        assert!((subs.clips[0].start - 102.0).abs() < 1e-6);
        assert!((subs.clips[0].end - 105.0).abs() < 1e-6);
        assert_eq!(subs.clips[1].text.as_deref(), Some("world"));
        assert!((subs.clips[1].start - 110.0).abs() < 1e-6);
        assert!((subs.clips[1].end - 114.0).abs() < 1e-6);
        assert_eq!(subs.clips[0].generated_from, Some(transcript));
        let again = subs_generate(d.clone(), Vec::new(), None).unwrap();
        assert_eq!(again.conflicts, vec!["stream.mkv + subs".to_string()]);
        assert!(again.created_track_ids.is_empty());
        let replaced = subs_generate(d.clone(), Vec::new(), Some("replace".to_string())).unwrap();
        assert_eq!(replaced.timeline.tracks[0].clips.len(), 2);
        assert!(replaced.created_track_ids.is_empty());
        let appended = subs_generate(d.clone(), Vec::new(), Some("append".to_string())).unwrap();
        assert_eq!(appended.timeline.tracks[0].clips.len(), 4);
        let loaded = read_timeline(&dir).unwrap().unwrap();
        assert_eq!(loaded, appended.timeline);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn subs_generate_targets_selected_clips_only() {
        let (dir, media, _) = wp6_project_dir();
        let d = dir.to_string_lossy().into_owned();
        let mut timeline = st_core::TimelineFile::new();
        let clip_id = timeline
            .create_clip(&wp6_record(media), 150.0, 100.0)
            .unwrap();
        timeline
            .set_window(clip_id, 100.0, 50.0, 150.0, 150.0)
            .unwrap();
        let other = timeline
            .create_clip(&wp6_record(media), 150.0, 200.0)
            .unwrap();
        st_core::save_json(&st_core::timeline_path(&dir), &timeline).unwrap();
        let dto = subs_generate(d.clone(), vec![other], None).unwrap();
        assert_eq!(dto.timeline.tracks.len(), 2);
        let subs = &dto.timeline.tracks[0];
        assert_eq!(subs.name, "stream.mkv + subs");
        assert!((subs.clips[0].start - 252.0).abs() < 1e-6);
        assert!((subs.clips[0].end - 255.0).abs() < 1e-6);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clip_remove_range_ripple_cuts_timeline() {
        let (dir, media, _) = wp6_project_dir();
        let d = dir.to_string_lossy().into_owned();
        let mut timeline = st_core::TimelineFile::new();
        let clip_id = timeline
            .create_clip(&wp6_record(media), 30.0, 10.0)
            .unwrap();
        st_core::save_json(&st_core::timeline_path(&dir), &timeline).unwrap();
        let updated = clip_remove_range(d, 20.0, 25.0).unwrap();
        assert_eq!(updated.tracks[0].clips.len(), 2);
        let left = &updated.tracks[0].clips[0];
        assert_eq!(left.id, clip_id);
        assert!((left.start - 10.0).abs() < 1e-6 && (left.end - 20.0).abs() < 1e-6);
        let right = &updated.tracks[0].clips[1];
        assert!((right.start - 20.0).abs() < 1e-6 && (right.end - 35.0).abs() < 1e-6);
        assert!((right.in_point.unwrap() - 15.0).abs() < 1e-6);
        assert!((right.out_point.unwrap() - 30.0).abs() < 1e-6);
        assert_eq!(read_timeline(&dir).unwrap().unwrap(), updated);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
