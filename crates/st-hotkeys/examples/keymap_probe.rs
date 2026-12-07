// Диагностика опросного бэкенда: печатает нажатые клавиши 5 секунд.
// Использование: cargo run -p st-hotkeys --example keymap_probe
// Запускать параллельно с fake_key — проверка, что опрос видит нажатия.

use device_query::{DeviceQuery, DeviceState};

fn main() {
    let state = DeviceState::new();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut seen = false;
    while std::time::Instant::now() < end {
        let keys = state.get_keys();
        if !keys.is_empty() {
            println!("{keys:?}");
            seen = true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !seen {
        println!("нажатий не увидел");
    }
}
