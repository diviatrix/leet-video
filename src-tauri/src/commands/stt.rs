use crate::*;

#[derive(Clone, Serialize)]
pub struct TranscribeProgress {
    stage: String,
    done: u32,
    total: u32,
    percent: u32,
}

fn emit_progress(app: &AppHandle, stage: &str, done: u32, total: u32, percent: u32) {
    let _ = app.emit(
        "transcribe-progress",
        TranscribeProgress {
            stage: stage.to_string(),
            done,
            total,
            percent,
        },
    );
}

#[derive(Serialize)]
pub struct TmpDir(PathBuf);

pub(crate) async fn run_cmd(cmd: &Path, args: &[&str]) -> Result<(), AppError> {
    let cmd = cmd.to_path_buf();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    tauri::async_runtime::spawn_blocking(move || {
        let out = st_core::process::tool_command(cmd)
            .args(&args)
            .output()
            .map_err(err)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "command failed (exit {}): {}",
                out.status.code().unwrap_or(-1),
                st_core::process::stderr_tail(&out)
            )
            .into())
        }
    })
    .await
    .map_err(err)?
}

pub(crate) fn transcript_for(timeline: &str) -> PathBuf {
    st_core::transcript_path_for_timeline(Path::new(timeline))
}

#[tauri::command]
pub async fn transcribe(
    app: AppHandle,
    video: String,
    timeline: String,
    language: String,
    resume: bool,
) -> Result<String, AppError> {
    emit_progress(&app, "load", 0, 1, 0);
    app.state::<AppState>()
        .transcribe_cancel
        .store(false, Ordering::SeqCst);
    let settings = app.state::<AppState>().config.lock().unwrap().clone();
    let engine = settings.stt.engine;
    if engine == st_core::SttEngine::None {
        return Err("select a speech recognition engine in Settings → AI".into());
    }
    let ai_client = match engine {
        st_core::SttEngine::Ai => Some(st_ai::AiClient::new(settings.ai.clone()).map_err(err)?),
        _ => None,
    };
    let local_model = match engine {
        st_core::SttEngine::Local => {
            let model = st_stt::catalog::model_by_id(&settings.stt.model)
                .ok_or_else(|| format!("unknown model: {}", settings.stt.model))?;
            let dir = st_core::models_dir().map_err(err)?;
            if !st_stt::catalog::is_installed(&dir, model) {
                return Err(format!("model not downloaded: {} (Settings → AI)", model.name).into());
            }
            Some((model, dir))
        }
        _ => None,
    };
    let ffmpeg = st_export::find_ffmpeg().map_err(err)?;
    let ffprobe = st_export::find_ffprobe().map_err(err)?;

    let tmp = TmpDir(std::env::temp_dir().join(format!("st-transcribe-{}", std::process::id())));
    std::fs::create_dir_all(&tmp.0).map_err(err)?;
    let wav = tmp.0.join("audio.wav");
    let video = PathBuf::from(video);
    if !video.is_file() {
        return Err(format!("video not found: {}", video.display()).into());
    }
    if !st_export::probe_has_audio(&ffprobe, &video)
        .await
        .unwrap_or(true)
    {
        return Err("video has no audio stream".into());
    }
    emit_progress(&app, "extract", 0, 1, 5);
    run_cmd(
        &ffmpeg,
        &[
            "-y",
            "-i",
            video.to_str().unwrap_or_default(),
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "wav",
            wav.to_str().unwrap_or_default(),
        ],
    )
    .await?;

    let duration = st_export::probe_duration(&ffprobe, &wav)
        .await
        .unwrap_or(0.0);
    if duration <= 0.0 {
        return Err("could not read audio duration".into());
    }

    let pause = settings.stt.pause_secs;
    let samples = st_stt::wav::pcm16_mono_16k(&wav).map_err(err)?;
    let phrases = st_stt::phrases::detect_phrases(&samples, pause);
    if phrases.is_empty() {
        return Err("no speech detected in the audio".into());
    }
    let out_path = transcript_for(&timeline);
    let mut transcript = if resume {
        st_core::load_transcript(&out_path)
            .ok()
            .flatten()
            .unwrap_or_else(|| st_core::TranscriptFile::new(language.clone()))
    } else {
        st_core::TranscriptFile::new(language.clone())
    };
    let start_idx = if resume {
        phrases
            .iter()
            .position(|(_, e)| *e > transcript.transcribed_secs + 0.01)
            .unwrap_or(phrases.len())
    } else {
        0
    };
    emit_progress(
        &app,
        "transcribe",
        start_idx as u32,
        phrases.len() as u32,
        10,
    );
    let rate = st_stt::wav::RATE as f64;
    if let Some((model, models_dir)) = local_model {
        let app2 = app.clone();
        let cancel = app.state::<AppState>().transcribe_cancel.clone();
        let out2 = out_path.clone();
        let language2 = language.clone();
        tauri::async_runtime::spawn_blocking(move || -> Result<(), AppError> {
            let transcriber =
                st_stt::Transcriber::load(model, &models_dir, st_stt::default_threads())
                    .map_err(err)?;
            for (i, (start, end)) in phrases.iter().enumerate().skip(start_idx) {
                if cancel.load(Ordering::SeqCst) {
                    emit_progress(
                        &app2,
                        "stopped",
                        i as u32,
                        phrases.len() as u32,
                        10 + (90 * i as u32 / phrases.len() as u32),
                    );
                    st_core::save_transcript(&out2, &transcript).map_err(err)?;
                    return Ok(());
                }
                let s = (*start * rate) as usize;
                let e = (*end * rate) as usize;
                let segs = transcriber
                    .transcribe(&samples[s..e.min(samples.len())], &language2)
                    .map_err(err)?;
                transcript.push_chunk(*start, segs);
                transcript.transcribed_secs = *end;
                st_core::save_transcript(&out2, &transcript).map_err(err)?;
                emit_progress(
                    &app2,
                    "transcribe",
                    (i + 1) as u32,
                    phrases.len() as u32,
                    10 + (90 * (i + 1) as u32 / phrases.len() as u32),
                );
            }
            transcript.transcribed_secs = duration;
            transcript.finish();
            st_core::save_transcript(&out2, &transcript).map_err(err)?;
            Ok(())
        })
        .await
        .map_err(err)??;
        return Ok(out_path.to_string_lossy().into_owned());
    }
    let client = ai_client.unwrap();
    for (i, (start, end)) in phrases.iter().enumerate().skip(start_idx) {
        if app
            .state::<AppState>()
            .transcribe_cancel
            .load(Ordering::SeqCst)
        {
            emit_progress(
                &app,
                "stopped",
                i as u32,
                phrases.len() as u32,
                10 + (90 * i as u32 / phrases.len() as u32),
            );
            st_core::save_transcript(&out_path, &transcript).map_err(err)?;
            return Ok(out_path.to_string_lossy().into_owned());
        }
        let s = (*start * rate) as usize;
        let e = (*end * rate) as usize;
        let slice_wav = tmp.0.join(format!("phrase-{i}.wav"));
        st_stt::wav::write_pcm16_mono_16k(&slice_wav, &samples[s..e.min(samples.len())])
            .map_err(err)?;
        let segs = client
            .transcribe(&slice_wav, &language)
            .await
            .map_err(err)?
            .segments;
        transcript.push_chunk(*start, segs);
        transcript.transcribed_secs = *end;
        st_core::save_transcript(&out_path, &transcript).map_err(err)?;
        emit_progress(
            &app,
            "transcribe",
            (i + 1) as u32,
            phrases.len() as u32,
            10 + (90 * (i + 1) as u32 / phrases.len() as u32),
        );
    }
    transcript.transcribed_secs = duration;
    transcript.finish();
    st_core::save_transcript(&out_path, &transcript).map_err(err)?;
    Ok(out_path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn load_transcript(timeline: String) -> Result<Option<st_core::TranscriptFile>, AppError> {
    let path = transcript_for(&timeline);
    st_core::load_transcript(&path).map_err(err)
}

#[derive(Serialize, Clone)]
pub struct SttModelStatus {
    id: String,
    name: String,
    family: String,
    filename: String,
    size_mb: u32,
    downloaded: bool,
}

#[tauri::command]
pub fn stt_models() -> Result<Vec<SttModelStatus>, AppError> {
    let dir = st_core::models_dir().map_err(err)?;
    Ok(st_stt::catalog::MODELS
        .iter()
        .map(|m| SttModelStatus {
            id: m.id.to_string(),
            name: m.name.to_string(),
            family: m.family.label().to_string(),
            filename: m.files[0].name.to_string(),
            size_mb: m.total_size_mb(),
            downloaded: st_stt::catalog::is_installed(&dir, m),
        })
        .collect())
}

#[tauri::command]
pub fn stt_models_dir() -> Result<String, AppError> {
    let dir = st_core::models_dir().map_err(err)?;
    Ok(dir.to_string_lossy().into_owned())
}

#[derive(Serialize, Clone)]
pub struct SttDownloadProgress {
    id: String,
    received: u64,
    total: u64,
}

#[tauri::command]
pub async fn stt_download(app: AppHandle, id: String) -> Result<String, AppError> {
    let model = st_stt::catalog::model_by_id(&id).ok_or_else(|| format!("unknown model: {id}"))?;
    let dir = st_core::models_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let estimate_all: u64 = model.files.iter().map(|f| f.size_mb as u64).sum::<u64>() * 1_000_000;
    let mut done_real: u64 = 0;
    let mut last_dest = dir.clone();
    for f in model.files {
        let dest = st_stt::catalog::file_path(&dir, model, f);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(err)?;
        }
        if dest.is_file() {
            done_real += std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
            last_dest = dest;
            continue;
        }
        let emit_app = app.clone();
        let emit_id = id.clone();
        let base = done_real;
        let file_est = f.size_mb as u64 * 1_000_000;
        downloader::download(f.url, &dest, move |p| {
            let file_total = if p.total > 0 {
                p.total
            } else {
                file_est.max(p.received)
            };
            let _ = emit_app.emit(
                "stt-download",
                SttDownloadProgress {
                    id: emit_id.clone(),
                    received: base + p.received,
                    total: base + file_total,
                },
            );
        })
        .await?;
        done_real += std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        last_dest = dest;
    }
    let _ = app.emit(
        "stt-download",
        SttDownloadProgress {
            id,
            received: done_real.max(estimate_all),
            total: done_real.max(estimate_all),
        },
    );
    Ok(last_dest.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn stt_delete(id: String) -> Result<(), AppError> {
    let model = st_stt::catalog::model_by_id(&id).ok_or_else(|| format!("unknown model: {id}"))?;
    let dir = st_core::models_dir().map_err(err)?;
    st_stt::catalog::remove(&dir, model).map_err(err)
}

#[tauri::command]
pub fn transcribe_cancel(state: State<'_, AppState>) {
    state.transcribe_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn transcript_edit(timeline: String, start: f64, text: String) -> Result<(), AppError> {
    let path = transcript_for(&timeline);
    let mut file = st_core::load_transcript(&path)
        .map_err(err)?
        .ok_or_else(|| "no transcript".to_string())?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("segment text is empty".into());
    }
    let seg = file
        .segments
        .iter_mut()
        .find(|s| (s.start - start).abs() < 0.001)
        .ok_or_else(|| "segment not found".to_string())?;
    seg.text = text;
    st_core::save_transcript(&path, &file).map_err(err)
}

#[tauri::command]
pub fn transcript_delete_segment(timeline: String, start: f64) -> Result<(), AppError> {
    let path = transcript_for(&timeline);
    let mut file = st_core::load_transcript(&path)
        .map_err(err)?
        .ok_or_else(|| "no transcript".to_string())?;
    file.segments.retain(|s| (s.start - start).abs() >= 0.001);
    st_core::save_transcript(&path, &file).map_err(err)
}

#[tauri::command]
pub fn transcript_delete(timeline: String) -> Result<(), AppError> {
    let path = transcript_for(&timeline);
    if path.exists() {
        std::fs::remove_file(&path).map_err(err)?;
    }
    Ok(())
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
