use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

#[tokio::test]
#[ignore]
async fn smoke_analyze_real_video() {
    let video = PathBuf::from(std::env::var("VDYN_SMOKE_VIDEO").expect("VDYN_SMOKE_VIDEO"));
    let ffmpeg =
        PathBuf::from(std::env::var("VDYN_SMOKE_FFMPEG").unwrap_or_else(|_| "ffmpeg".into()));
    let ffprobe =
        PathBuf::from(std::env::var("VDYN_SMOKE_FFPROBE").unwrap_or_else(|_| "ffprobe".into()));
    let opts = st_dynamic::AnalyzeOptions {
        matrix_size: 16,
        frame_step: 12,
    };
    let cancel = AtomicBool::new(false);
    let start = std::time::Instant::now();
    let file = st_dynamic::analyze(&video, &ffmpeg, &ffprobe, opts, &cancel, |_| {})
        .await
        .expect("analyze");
    println!(
        "frames: {} in {:?} | first t {:.3} last t {:.3}",
        file.frames.len(),
        start.elapsed(),
        file.frames.first().map(|f| f.t).unwrap_or(0.0),
        file.frames.last().map(|f| f.t).unwrap_or(0.0),
    );
    assert!(!file.frames.is_empty());
    assert!(file.frames.windows(2).all(|w| w[1].t > w[0].t));
    let samples = st_dynamic::dyn_samples(&file);
    assert!(!samples.is_empty());
}
