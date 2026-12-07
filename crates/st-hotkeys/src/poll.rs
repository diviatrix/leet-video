//! Опросный бэкенд хоткеев (Windows, Linux/X11): `device_query`, 20 мс.
//! Точность опроса ≪ 0.1 с — порог проекта.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use device_query::{DeviceQuery, DeviceState, Keycode};
use tokio::sync::mpsc;

use crate::{combo_pressed, Combo, Key, KeyEvent};

const POLL_INTERVAL: Duration = Duration::from_millis(20);

trait KeySource {
    fn pressed(&self) -> HashSet<Key>;
}

struct DeviceQuerySource {
    state: DeviceState,
}

impl DeviceQuerySource {
    fn new() -> Self {
        Self {
            state: DeviceState::new(),
        }
    }
}

impl KeySource for DeviceQuerySource {
    fn pressed(&self) -> HashSet<Key> {
        self.state
            .get_keys()
            .iter()
            .filter_map(|kc| to_key(*kc))
            .collect()
    }
}

fn to_key(kc: Keycode) -> Option<Key> {
    Some(match kc {
        Keycode::Key0 => Key::Digit(0),
        Keycode::Key1 => Key::Digit(1),
        Keycode::Key2 => Key::Digit(2),
        Keycode::Key3 => Key::Digit(3),
        Keycode::Key4 => Key::Digit(4),
        Keycode::Key5 => Key::Digit(5),
        Keycode::Key6 => Key::Digit(6),
        Keycode::Key7 => Key::Digit(7),
        Keycode::Key8 => Key::Digit(8),
        Keycode::Key9 => Key::Digit(9),
        Keycode::A => Key::Char('a'),
        Keycode::B => Key::Char('b'),
        Keycode::C => Key::Char('c'),
        Keycode::D => Key::Char('d'),
        Keycode::E => Key::Char('e'),
        Keycode::F => Key::Char('f'),
        Keycode::G => Key::Char('g'),
        Keycode::H => Key::Char('h'),
        Keycode::I => Key::Char('i'),
        Keycode::J => Key::Char('j'),
        Keycode::K => Key::Char('k'),
        Keycode::L => Key::Char('l'),
        Keycode::M => Key::Char('m'),
        Keycode::N => Key::Char('n'),
        Keycode::O => Key::Char('o'),
        Keycode::P => Key::Char('p'),
        Keycode::Q => Key::Char('q'),
        Keycode::R => Key::Char('r'),
        Keycode::S => Key::Char('s'),
        Keycode::T => Key::Char('t'),
        Keycode::U => Key::Char('u'),
        Keycode::V => Key::Char('v'),
        Keycode::W => Key::Char('w'),
        Keycode::X => Key::Char('x'),
        Keycode::Y => Key::Char('y'),
        Keycode::Z => Key::Char('z'),
        Keycode::F1 => Key::F(1),
        Keycode::F2 => Key::F(2),
        Keycode::F3 => Key::F(3),
        Keycode::F4 => Key::F(4),
        Keycode::F5 => Key::F(5),
        Keycode::F6 => Key::F(6),
        Keycode::F7 => Key::F(7),
        Keycode::F8 => Key::F(8),
        Keycode::F9 => Key::F(9),
        Keycode::F10 => Key::F(10),
        Keycode::F11 => Key::F(11),
        Keycode::F12 => Key::F(12),
        Keycode::F13 => Key::F(13),
        Keycode::F14 => Key::F(14),
        Keycode::F15 => Key::F(15),
        Keycode::F16 => Key::F(16),
        Keycode::F17 => Key::F(17),
        Keycode::F18 => Key::F(18),
        Keycode::F19 => Key::F(19),
        Keycode::F20 => Key::F(20),
        Keycode::Escape => Key::Escape,
        Keycode::Space => Key::Space,
        Keycode::Enter | Keycode::NumpadEnter => Key::Enter,
        Keycode::Tab => Key::Tab,
        Keycode::Backspace => Key::Backspace,
        Keycode::Minus | Keycode::NumpadSubtract => Key::Minus,
        Keycode::Equal | Keycode::NumpadEquals => Key::Equal,
        Keycode::Comma => Key::Comma,
        Keycode::Dot | Keycode::NumpadDecimal => Key::Period,
        Keycode::Slash | Keycode::NumpadDivide => Key::Slash,
        Keycode::Grave => Key::Grave,
        Keycode::LControl | Keycode::RControl => Key::Control,
        Keycode::LShift | Keycode::RShift => Key::Shift,
        Keycode::LAlt | Keycode::RAlt | Keycode::LOption | Keycode::ROption => Key::Alt,
        Keycode::Command | Keycode::LMeta | Keycode::RMeta => Key::Super,
        Keycode::Numpad0 => Key::Digit(0),
        Keycode::Numpad1 => Key::Digit(1),
        Keycode::Numpad2 => Key::Digit(2),
        Keycode::Numpad3 => Key::Digit(3),
        Keycode::Numpad4 => Key::Digit(4),
        Keycode::Numpad5 => Key::Digit(5),
        Keycode::Numpad6 => Key::Digit(6),
        Keycode::Numpad7 => Key::Digit(7),
        Keycode::Numpad8 => Key::Digit(8),
        Keycode::Numpad9 => Key::Digit(9),
        _ => return None,
    })
}

/// Цикл опроса: срабатывание по фронту нажатия комбинации.
pub(crate) fn run(
    bindings: Vec<(String, Combo)>,
    tx: mpsc::UnboundedSender<KeyEvent>,
    stop: Arc<AtomicBool>,
) {
    let source = DeviceQuerySource::new();
    let mut was_pressed: Vec<bool> = vec![false; bindings.len()];
    while !stop.load(Ordering::SeqCst) {
        let pressed = source.pressed();
        for (i, (flag_id, combo)) in bindings.iter().enumerate() {
            let now = combo_pressed(combo, &pressed);
            if now
                && !was_pressed[i]
                && tx
                    .send(KeyEvent {
                        flag_id: flag_id.clone(),
                    })
                    .is_err()
            {
                return; // приёмник закрыт
            }
            was_pressed[i] = now;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}
