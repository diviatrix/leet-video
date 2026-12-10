use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

#[tokio::test]
#[ignore]
async fn smoke_vdyn_persists_across_reopen() {
    let src = PathBuf::from(std::env::var("VDYN_SMOKE_VIDEO").expect("VDYN_SMOKE_VIDEO"));
    let dir = std::env::temp_dir().join(format!("st-vdyn-persist-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let video = dir.join("clip.mp4");
    std::fs::copy(&src, &video).unwrap();
    let ffmpeg =
        PathBuf::from(std::env::var("VDYN_SMOKE_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_string()));
    let ffprobe = PathBuf::from(
        std::env::var("VDYN_SMOKE_FFPROBE").unwrap_or_else(|_| "ffprobe".to_string()),
    );
    let opts = st_dynamic::AnalyzeOptions {
        matrix_size: 16,
        frame_step: 12,
    };
    let cancel = AtomicBool::new(false);
    let file = st_dynamic::analyze(&video, &ffmpeg, &ffprobe, opts, &cancel, |_| {})
        .await
        .expect("analyze");
    st_dynamic::write_vdyn(&st_dynamic::vdyn_path(&video), &file).expect("write");
    let path = st_dynamic::vdyn_path(&video);
    assert!(path.is_file(), "cache file written");
    drop(file);
    let loaded = st_dynamic::read_vdyn(&path).expect("read");
    assert_eq!(loaded.matrix_size, opts.matrix_size);
    assert_eq!(loaded.frame_step, opts.frame_step);
    assert!(
        st_dynamic::is_fresh(&loaded, &video, opts),
        "cache must be fresh after reload with same opts"
    );
    let other = st_dynamic::AnalyzeOptions {
        matrix_size: 32,
        frame_step: 12,
    };
    assert!(
        !st_dynamic::is_fresh(&loaded, &video, other),
        "different opts must invalidate"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
