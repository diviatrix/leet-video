// Ручная проверка системного хэндлера хоткеев (docs/behavior.md → «Хоткеи»).
//
// Запуск: `cargo run -p st-hotkeys --example portal_probe`
// Регистрирует `Ctrl+Alt+P` (при первом запуске DE покажет диалог согласия),
// печатает фактически зарегистрированные триггеры и срабатывания.
// Выход — Ctrl+C.

use st_hotkeys::{parse_combo, start, support};

fn main() {
    println!("support = {:?}", support());
    let combo = parse_combo("Ctrl+Alt+P").expect("корректная комбинация");
    let (_engine, mut rx) = match start(
        vec![("probe".to_string(), combo)],
        Some("dev.streamtracker.app".into()),
    ) {
        Ok(started) => started,
        Err(e) => {
            eprintln!("не удалось стартовать: {e}");
            std::process::exit(1);
        }
    };
    println!("ожидаю Ctrl+Alt+P... (Ctrl+C — выход)");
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
