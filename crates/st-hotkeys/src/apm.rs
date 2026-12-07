//! Перехват ввода для записи APM (docs/behavior.md → «APM»).
//!
//! Опрос клавиатуры и мыши раз в 20 мс (`device_query`), точность ≪ 0.1 с —
//! порог проекта. Считаются только фронты нажатий (удержание и автоповтор не
//! засчитываются). Клавиши фильтруются по набору пользователя (`keys`), мышь
//! фильтров не имеет — считаются клики левой/правой/средней кнопок, колесо не
//! считается.
//!
//! Приватность: опрашивается только то, что включено. Выключенный тоггл
//! клавиатуры/мыши — устройство вообще не опрашивается; без обоих тогглов
//! перехват не запускается вовсе (см. docs/behavior.md → «APM»).
//!
//! Исключения по приложениям: активное окно опрашивается раз в 500 мс; пока
//! оно совпадает с `excluded_apps` (подстрока, без учёта регистра), действия
//! не отправляются. Сопоставление идёт с классом и заголовком окна
//! (`active_window`); если активное окно определить нельзя, действия считается
//! (лучше лишние данные, чем пропавшие).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use device_query::{DeviceQuery, DeviceState, Keycode};
use tokio::sync::mpsc;

const POLL_INTERVAL: Duration = Duration::from_millis(20);
const WINDOW_POLL: Duration = Duration::from_millis(500);

/// Настройки перехвата APM.
#[derive(Debug, Clone, Default)]
pub struct ApmSettings {
    /// Считать нажатия клавиш.
    pub keyboard: bool,
    /// Считать клики мыши.
    pub mouse: bool,
    /// Отслеживаемые клавиши — коды DOM `KeyboardEvent.code`.
    pub keys: HashSet<String>,
    /// Имена/классы окон, в которых действия игнорируются.
    pub excluded_apps: Vec<String>,
}

/// Действие пользователя.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApmAction {
    /// Нажатие клавиши; `code` — код DOM `KeyboardEvent.code`.
    Key { code: String },
    /// Клик кнопки мыши: 1 — левая, 2 — правая, 3 — средняя.
    Mouse { button: u8 },
}

/// Событие перехваченного действия.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApmEvent {
    pub action: ApmAction,
}

/// Хэндл перехвата; остановка — `stop()` или drop.
pub struct ApmEngine {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ApmEngine {
    /// Останавливает перехват и дожидается завершения потока.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for ApmEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Запускает перехват ввода для APM. Остановка — drop `ApmEngine`.
pub fn start_apm(settings: ApmSettings) -> (ApmEngine, mpsc::UnboundedReceiver<ApmEvent>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let join = std::thread::spawn(move || run(settings, tx, stop_thread));
    (
        ApmEngine {
            stop,
            join: Some(join),
        },
        rx,
    )
}

/// Совпадает ли активное окно с исключениями (подстрока, без учёта регистра).
fn is_excluded(active: &str, patterns: &[String]) -> bool {
    let active = active.to_lowercase();
    patterns
        .iter()
        .any(|p| !p.trim().is_empty() && active.contains(&p.trim().to_lowercase()))
}

fn run(settings: ApmSettings, tx: mpsc::UnboundedSender<ApmEvent>, stop: Arc<AtomicBool>) {
    let state = DeviceState::new();
    let mut watcher = if settings.excluded_apps.is_empty() {
        None
    } else {
        active_window::Watcher::new()
    };
    let mut prev_keys: HashSet<Keycode> = HashSet::new();
    let mut prev_buttons = [false; 4]; // индексы 1..=3
    let mut excluded = false;
    let mut next_window_poll = Instant::now();

    while !stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        if watcher.is_some() && now >= next_window_poll {
            if let Some(w) = watcher.as_mut() {
                let active = w.active().unwrap_or_default();
                excluded = is_excluded(&active, &settings.excluded_apps);
            }
            next_window_poll = now + WINDOW_POLL;
        }

        // Устройства опрашиваются только когда включён их учёт — выключенный
        // тоггл означает, что за устройством вообще не следим.
        let keys: HashSet<Keycode> = if settings.keyboard {
            state.get_keys().into_iter().collect()
        } else {
            HashSet::new()
        };
        let mouse = if settings.mouse {
            Some(state.get_mouse())
        } else {
            None
        };

        if !excluded {
            if settings.keyboard {
                for kc in &keys {
                    if prev_keys.contains(kc) {
                        continue;
                    }
                    let Some(code) = key_code(*kc) else { continue };
                    if settings.keys.contains(code) {
                        let ev = ApmEvent {
                            action: ApmAction::Key {
                                code: code.to_string(),
                            },
                        };
                        if tx.send(ev).is_err() {
                            return; // приёмник закрыт
                        }
                    }
                }
            }
            if let Some(mouse) = &mouse {
                for (button, was) in prev_buttons.iter().enumerate().skip(1) {
                    let pressed = mouse.button_pressed.get(button).copied().unwrap_or(false);
                    if pressed && !*was {
                        let ev = ApmEvent {
                            action: ApmAction::Mouse {
                                button: button as u8,
                            },
                        };
                        if tx.send(ev).is_err() {
                            return;
                        }
                    }
                }
            }
        }

        // Предыдущее состояние обновляем всегда (и в исключённых окнах):
        // нажатие, начатое в Telegram, не должно засчитаться после переключения.
        prev_keys = keys;
        if let Some(mouse) = &mouse {
            for (button, was) in prev_buttons.iter_mut().enumerate().skip(1) {
                *was = mouse.button_pressed.get(button).copied().unwrap_or(false);
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Код клавиши в терминах DOM `KeyboardEvent.code` (см. docs/schema.md → «APM»).
///
/// Не все клавиши 104-клавишной раскладки видит опросный бэкенд:
/// `PrintScreen`, `ScrollLock`, `Pause`, `NumLock`, `ContextMenu` не имеют
/// представления в `device_query` — их нажатия не считаются ни на одной ОС.
pub fn key_code(kc: Keycode) -> Option<&'static str> {
    use Keycode::*;
    Some(match kc {
        A => "KeyA",
        B => "KeyB",
        C => "KeyC",
        D => "KeyD",
        E => "KeyE",
        F => "KeyF",
        G => "KeyG",
        H => "KeyH",
        I => "KeyI",
        J => "KeyJ",
        K => "KeyK",
        L => "KeyL",
        M => "KeyM",
        N => "KeyN",
        O => "KeyO",
        P => "KeyP",
        Q => "KeyQ",
        R => "KeyR",
        S => "KeyS",
        T => "KeyT",
        U => "KeyU",
        V => "KeyV",
        W => "KeyW",
        X => "KeyX",
        Y => "KeyY",
        Z => "KeyZ",
        Key0 => "Digit0",
        Key1 => "Digit1",
        Key2 => "Digit2",
        Key3 => "Digit3",
        Key4 => "Digit4",
        Key5 => "Digit5",
        Key6 => "Digit6",
        Key7 => "Digit7",
        Key8 => "Digit8",
        Key9 => "Digit9",
        F1 => "F1",
        F2 => "F2",
        F3 => "F3",
        F4 => "F4",
        F5 => "F5",
        F6 => "F6",
        F7 => "F7",
        F8 => "F8",
        F9 => "F9",
        F10 => "F10",
        F11 => "F11",
        F12 => "F12",
        F13 => "F13",
        F14 => "F14",
        F15 => "F15",
        F16 => "F16",
        F17 => "F17",
        F18 => "F18",
        F19 => "F19",
        F20 => "F20",
        Escape => "Escape",
        Space => "Space",
        Enter => "Enter",
        NumpadEnter => "NumpadEnter",
        Tab => "Tab",
        Backspace => "Backspace",
        CapsLock => "CapsLock",
        Insert => "Insert",
        Delete => "Delete",
        Home => "Home",
        End => "End",
        PageUp => "PageUp",
        PageDown => "PageDown",
        Up => "ArrowUp",
        Down => "ArrowDown",
        Left => "ArrowLeft",
        Right => "ArrowRight",
        LControl => "ControlLeft",
        RControl => "ControlRight",
        LShift => "ShiftLeft",
        RShift => "ShiftRight",
        LAlt => "AltLeft",
        RAlt => "AltRight",
        LOption => "AltLeft",
        ROption => "AltRight",
        Command | LMeta => "MetaLeft",
        RMeta => "MetaRight",
        Numpad0 => "Numpad0",
        Numpad1 => "Numpad1",
        Numpad2 => "Numpad2",
        Numpad3 => "Numpad3",
        Numpad4 => "Numpad4",
        Numpad5 => "Numpad5",
        Numpad6 => "Numpad6",
        Numpad7 => "Numpad7",
        Numpad8 => "Numpad8",
        Numpad9 => "Numpad9",
        NumpadAdd => "NumpadAdd",
        NumpadSubtract => "NumpadSubtract",
        NumpadMultiply => "NumpadMultiply",
        NumpadDivide => "NumpadDivide",
        NumpadEquals => "NumpadEqual",
        NumpadDecimal => "NumpadDecimal",
        Grave => "Backquote",
        Minus => "Minus",
        Equal => "Equal",
        LeftBracket => "BracketLeft",
        RightBracket => "BracketRight",
        BackSlash => "Backslash",
        Semicolon => "Semicolon",
        Apostrophe => "Quote",
        Comma => "Comma",
        Dot => "Period",
        Slash => "Slash",
    })
}

// ---------------------------------------------------------------------------
// Активное окно (для исключений по приложениям)
// ---------------------------------------------------------------------------

/// Имя активного окна: класс + заголовок.
#[cfg(not(windows))]
mod active_window {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt};
    use x11rb::rust_connection::RustConnection;

    pub(super) struct Watcher {
        conn: RustConnection,
        root: u32,
        atom_active: Atom,
        /// Свойства окна с именем: `WM_CLASS`, `_NET_WM_NAME`, `WM_NAME`.
        atom_names: [Atom; 3],
    }

    impl Watcher {
        pub(super) fn new() -> Option<Self> {
            let (conn, screen) = x11rb::connect(None).ok()?;
            let root = conn.setup().roots[screen].root;
            let intern = |name: &str| -> Option<Atom> {
                Some(
                    conn.intern_atom(false, name.as_bytes())
                        .ok()?
                        .reply()
                        .ok()?
                        .atom,
                )
            };
            let atom_active = intern("_NET_ACTIVE_WINDOW")?;
            let atom_names = [
                intern("WM_CLASS")?,
                intern("_NET_WM_NAME")?,
                intern("WM_NAME")?,
            ];
            Some(Self {
                conn,
                root,
                atom_active,
                atom_names,
            })
        }

        pub(super) fn active(&mut self) -> Option<String> {
            let cookie = self
                .conn
                .get_property(false, self.root, self.atom_active, AtomEnum::WINDOW, 0, 1)
                .ok()?;
            let prop = cookie.reply().ok()?;
            let win = prop.value32()?.next()?;
            if win == 0 {
                return None;
            }
            let mut parts: Vec<String> = Vec::new();
            for atom in self.atom_names {
                let Ok(cookie) = self
                    .conn
                    .get_property(false, win, atom, AtomEnum::ANY, 0, 1024)
                else {
                    continue;
                };
                let Ok(reply) = cookie.reply() else { continue };
                // WM_CLASS — два имени через \0, остальное — строки; всё в одну
                // строку: сопоставление с исключениями идёт по подстроке.
                let text = String::from_utf8_lossy(&reply.value).replace('\0', " ");
                let text = text.trim();
                if !text.is_empty() {
                    parts.push(text.to_string());
                }
            }
            (!parts.is_empty()).then(|| parts.join(" "))
        }
    }
}

/// Имя активного окна (Windows: класс + заголовок foreground-окна).
#[cfg(windows)]
mod active_window {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowTextW,
    };

    pub(super) struct Watcher;

    impl Watcher {
        pub(super) fn new() -> Option<Self> {
            Some(Self)
        }

        pub(super) fn active(&mut self) -> Option<String> {
            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.is_invalid() {
                    return None;
                }
                let mut buf = [0u16; 256];
                let n = GetWindowTextW(hwnd, &mut buf);
                let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                let n = GetClassNameW(hwnd, &mut buf);
                let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                let s = format!("{class} {title}");
                (!s.trim().is_empty()).then_some(s)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_codes_follow_dom_names() {
        assert_eq!(key_code(Keycode::W), Some("KeyW"));
        assert_eq!(key_code(Keycode::Key1), Some("Digit1"));
        assert_eq!(key_code(Keycode::LShift), Some("ShiftLeft"));
        assert_eq!(key_code(Keycode::Numpad7), Some("Numpad7"));
        assert_eq!(key_code(Keycode::Grave), Some("Backquote"));
    }

    #[test]
    fn exclusion_matches_substring_case_insensitive() {
        let patterns = vec!["Telegram".to_string(), "Discord".to_string()];
        assert!(is_excluded("telegram-desktop Telegram", &patterns));
        assert!(is_excluded("Discord — дружеский чат", &patterns));
        assert!(!is_excluded("Steam", &patterns));
        assert!(!is_excluded("anything", &[]));
    }

    #[test]
    fn presets_only_use_capturable_codes() {
        // Все клавиши профилей обязаны быть видны перехвату: сверяем с полным
        // набором кодов, который умеет опрашивать бэкенд (все Keycode).
        let known: HashSet<&str> = [
            Keycode::Key0,
            Keycode::Key1,
            Keycode::Key2,
            Keycode::Key3,
            Keycode::Key4,
            Keycode::Key5,
            Keycode::Key6,
            Keycode::Key7,
            Keycode::Key8,
            Keycode::Key9,
            Keycode::A,
            Keycode::B,
            Keycode::C,
            Keycode::D,
            Keycode::E,
            Keycode::F,
            Keycode::G,
            Keycode::H,
            Keycode::I,
            Keycode::J,
            Keycode::K,
            Keycode::L,
            Keycode::M,
            Keycode::N,
            Keycode::O,
            Keycode::P,
            Keycode::Q,
            Keycode::R,
            Keycode::S,
            Keycode::T,
            Keycode::U,
            Keycode::V,
            Keycode::W,
            Keycode::X,
            Keycode::Y,
            Keycode::Z,
            Keycode::F1,
            Keycode::F2,
            Keycode::F3,
            Keycode::F4,
            Keycode::F5,
            Keycode::F6,
            Keycode::F7,
            Keycode::F8,
            Keycode::F9,
            Keycode::F10,
            Keycode::F11,
            Keycode::F12,
            Keycode::F13,
            Keycode::F14,
            Keycode::F15,
            Keycode::F16,
            Keycode::F17,
            Keycode::F18,
            Keycode::F19,
            Keycode::F20,
            Keycode::Escape,
            Keycode::Space,
            Keycode::LControl,
            Keycode::RControl,
            Keycode::LShift,
            Keycode::RShift,
            Keycode::LAlt,
            Keycode::RAlt,
            Keycode::Command,
            Keycode::LOption,
            Keycode::ROption,
            Keycode::LMeta,
            Keycode::RMeta,
            Keycode::Enter,
            Keycode::Up,
            Keycode::Down,
            Keycode::Left,
            Keycode::Right,
            Keycode::Backspace,
            Keycode::CapsLock,
            Keycode::Tab,
            Keycode::Home,
            Keycode::End,
            Keycode::PageUp,
            Keycode::PageDown,
            Keycode::Insert,
            Keycode::Delete,
            Keycode::Numpad0,
            Keycode::Numpad1,
            Keycode::Numpad2,
            Keycode::Numpad3,
            Keycode::Numpad4,
            Keycode::Numpad5,
            Keycode::Numpad6,
            Keycode::Numpad7,
            Keycode::Numpad8,
            Keycode::Numpad9,
            Keycode::NumpadSubtract,
            Keycode::NumpadAdd,
            Keycode::NumpadDivide,
            Keycode::NumpadMultiply,
            Keycode::NumpadEquals,
            Keycode::NumpadEnter,
            Keycode::NumpadDecimal,
            Keycode::Grave,
            Keycode::Minus,
            Keycode::Equal,
            Keycode::LeftBracket,
            Keycode::RightBracket,
            Keycode::BackSlash,
            Keycode::Semicolon,
            Keycode::Apostrophe,
            Keycode::Comma,
            Keycode::Dot,
            Keycode::Slash,
        ]
        .into_iter()
        .filter_map(key_code)
        .collect();
        for code in st_core::APM_PRESET_FPS
            .iter()
            .chain(st_core::APM_PRESET_MOBA)
        {
            assert!(known.contains(code), "клавиша {code} не видна перехвату");
        }
    }
}
