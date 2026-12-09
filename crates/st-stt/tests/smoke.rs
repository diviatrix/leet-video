use std::path::PathBuf;

#[test]
#[ignore]
fn smoke_transcribe_real_model() {
    let id = std::env::var("STT_SMOKE_MODEL").expect("STT_SMOKE_MODEL");
    let models_dir =
        PathBuf::from(std::env::var("STT_SMOKE_MODELS_DIR").expect("STT_SMOKE_MODELS_DIR"));
    let wav = PathBuf::from(std::env::var("STT_SMOKE_WAV").expect("STT_SMOKE_WAV"));
    let model = st_stt::catalog::model_by_id(&id).expect("catalog id");
    let segments = st_stt::transcribe(model, &models_dir, &wav, st_stt::default_threads(), "auto")
        .expect("transcribe");
    for s in &segments {
        println!("{:.2}-{:.2} {}", s.start, s.end, s.text);
    }
    assert!(!segments.is_empty());
    assert!(segments
        .iter()
        .all(|s| s.end >= s.start && !s.text.is_empty()));
}
