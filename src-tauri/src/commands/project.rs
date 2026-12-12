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
    let timeline = st_core::load_timeline(p).map_err(err)?;
    let dir = p
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let is_project = p
        .file_name()
        .map(|name| name == st_core::TIMELINE_FILE)
        .unwrap_or(false)
        || st_core::manifest_path(&dir).exists();
    let video_name = st_core::load_manifest(&dir)
        .map_err(err)?
        .map(|manifest| manifest.video_file)
        .filter(|name| !name.is_empty())
        .or_else(|| {
            timeline
                .as_ref()
                .and_then(|tl| tl.source.video_file.clone())
        });
    let video_path = video_name.clone().and_then(|name| {
        let mut candidates = vec![dir.join(&name)];
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join(&name));
        }
        candidates.into_iter().find(|candidate| candidate.exists())
    });
    if let Some(video) = video_path {
        return load_video_project(&video);
    }
    let clips_path = if is_project {
        st_core::clips_path(&dir)
    } else {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        dir.join(format!("{stem}.clips.json"))
    };
    let clips = st_core::load_clips(&clips_path).map_err(err)?;
    let tracks_path = st_core::tracks_path(&dir);
    let tracks =
        st_core::load_tracks_or_create(&dir, &video_name.unwrap_or_default()).map_err(err)?;
    Ok(ProjectDto {
        known_marker_ids: timeline
            .as_ref()
            .map(|tl| tl.markers.iter().map(|m| m.id).collect())
            .unwrap_or_default(),
        video_path: None,
        timeline_path: p.to_string_lossy().into_owned(),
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
    let manifest = st_core::load_manifest(&target.join(&stem_name))
        .map_err(err)?
        .ok_or_else(|| "the project manifest is empty".to_string())?;
    let video = target.join(&manifest.video_file);
    if !video.exists() {
        return Err(format!(
            "video file not found in the archive: {}",
            manifest.video_file
        )
        .into());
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
