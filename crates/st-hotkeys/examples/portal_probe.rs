use st_hotkeys::{parse_combo, start, support};

fn main() {
    println!("support = {:?}", support());
    let combo = parse_combo("Ctrl+Alt+P").expect("valid combination");
    let (_engine, mut rx) = match start(
        vec![("probe".to_string(), combo)],
        Some("dev.streamtracker.app".into()),
    ) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("failed to start: {e}");
            std::process::exit(1);
        }
    };
    println!("waiting for Ctrl+Alt+P... (Ctrl+C to quit)");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        while let Some(event) = rx.recv().await {
            println!("ACTIVATED: {}", event.flag_id);
        }
    });
}
