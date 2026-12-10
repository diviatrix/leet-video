use std::sync::atomic::AtomicBool;

#[tokio::test]
#[ignore]
async fn smoke_highlight_candidates_real_video() {
    let video = std::path::PathBuf::from(
        std::env::var("HIGHLIGHT_SMOKE_VIDEO").expect("HIGHLIGHT_SMOKE_VIDEO"),
    );
    let ffmpeg = st_export::find_ffmpeg().expect("ffmpeg");
    let ffprobe = st_export::find_ffprobe().expect("ffprobe");
    let cancel = AtomicBool::new(false);
    let file = st_dynamic::analyze(
        &video,
        &ffmpeg,
        &ffprobe,
        st_dynamic::AnalyzeOptions {
            matrix_size: 16,
            frame_step: 12,
        },
        &cancel,
        |_| {},
    )
    .await
    .expect("analyze");
    let samples: Vec<st_highlight::DynSample> = st_dynamic::dyn_samples(&file)
        .into_iter()
        .map(|s| st_highlight::DynSample { t: s.t, d: s.d })
        .collect();
    let candidates =
        st_highlight::build_candidates(&samples, &[], &[], &[], &st_highlight::Options::default());
    println!("candidates: {candidates:?}");
    assert!(!candidates.is_empty());
    let items: Vec<st_core::HighlightItem> = candidates
        .iter()
        .map(|c| st_core::HighlightItem {
            start: c.start,
            end: c.end,
            score: c.score,
            reason: "x".into(),
            sources: c.sources.iter().map(|s| s.to_string()).collect(),
        })
        .collect();
    let file = st_core::HighlightsFile::new(items, false);
    let path = std::env::temp_dir().join("st-highlight-smoke.highlights.json");
    st_core::save_highlights(&path, &file).expect("save");
    let loaded = st_core::load_highlights(&path).unwrap().unwrap();
    assert_eq!(loaded, file);
    std::fs::remove_file(&path).unwrap();
}
