// Инъекция нажатий клавиш через XTEST (X11) — для проверки опросного бэкенда
// хоткеев без физической клавиатуры (docs/behavior.md → «Хоткеи»).
//
// Использование: cargo run -p st-hotkeys --example fake_key -- ctrl+alt+m
// Комбинация задаётся в формате st-hotkeys (Ctrl+Alt+1, Super+~ и т.д.).

use st_hotkeys::{parse_combo, Key};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xtest::ConnectionExt as _;

const KEY_PRESS: u8 = 2;
const KEY_RELEASE: u8 = 3;

fn keysym(key: Key) -> u32 {
    match key {
        Key::Control => 0xffe3, // Control_L
        Key::Alt => 0xffe9,     // Alt_L
        Key::Shift => 0xffe1,   // Shift_L
        Key::Super => 0xffeb,   // Super_L
        Key::Char(c) => c.to_ascii_lowercase() as u32,
        Key::Digit(d) => b'0' as u32 + d as u32,
        Key::F(n) => 0xffbe + n as u32 - 1,
        Key::Escape => 0xff1b,
        Key::Space => 0x0020,
        Key::Enter => 0xff0d,
        Key::Tab => 0xff09,
        Key::Backspace => 0xff08,
        Key::Minus => 0x002d,
        Key::Equal => 0x003d,
        Key::Comma => 0x002c,
        Key::Period => 0x002e,
        Key::Slash => 0x002f,
        Key::Grave => 0x0060,
    }
}

fn main() {
    let input = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "ctrl+alt+m".into());
    let combo = parse_combo(&input).expect("корректная комбинация");

    let mut keys = Vec::new();
    if combo.ctrl {
        keys.push(Key::Control);
    }
    if combo.alt {
        keys.push(Key::Alt);
    }
    if combo.shift {
        keys.push(Key::Shift);
    }
    if combo.super_key {
        keys.push(Key::Super);
    }
    keys.push(combo.key);

    let (conn, _screen) = x11rb::connect(None).expect("X11 соединение (нужен DISPLAY)");
    let setup = conn.setup();
    let min = setup.min_keycode;
    let count = setup.max_keycode - min + 1;
    let map = conn
        .get_keyboard_mapping(min, count)
        .expect("запрос клавиатурной раскладки")
        .reply()
        .expect("ответ раскладки");
    let per_keycode = map.keysyms_per_keycode as usize;

    let keycode_for = |key: Key| -> u8 {
        let want = keysym(key);
        for (i, chunk) in map.keysyms.chunks(per_keycode).enumerate() {
            if chunk.contains(&want) {
                return min + i as u8;
            }
        }
        panic!("клавиша {key:?} (keysym {want:#x}) не найдена в раскладке");
    };

    let codes: Vec<u8> = keys.iter().map(|k| keycode_for(*k)).collect();
    for &code in &codes {
        conn.xtest_fake_input(KEY_PRESS, code, 0, 0, 0, 0, 0)
            .expect("XTEST press");
    }
    conn.flush().ok();
    // Диагностика: видит ли X-сервер нажатия в состоянии клавиатуры.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let keymap = conn
        .query_keymap()
        .expect("query_keymap")
        .reply()
        .expect("reply");
    for &code in &codes {
        let byte = keymap.keys[(code / 8) as usize];
        let down = byte & (1 << (code % 8)) != 0;
        println!("keycode {code}: {}", if down { "DOWN" } else { "не виден" });
    }
    // Держим достаточно долго для опроса (20 мс × несколько циклов).
    std::thread::sleep(std::time::Duration::from_millis(120));
    for &code in codes.iter().rev() {
        conn.xtest_fake_input(KEY_RELEASE, code, 0, 0, 0, 0, 0)
            .expect("XTEST release");
    }
    conn.flush().ok();
    println!("нажато: {input}");
}
