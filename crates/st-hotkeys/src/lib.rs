//! Глобальные хоткеи stream-tracker.
//!
//! Три бэкенда (docs/behavior.md → «Хоткеи»):
//! * **XGrabKey** (Linux, основной) — пассивный захват клавиш X-сервера,
//!   тот же механизм, что у Guake: без регистрации в DE и диалогов;
//!   работает на X11 и через XWayland на Wayland (KWin);
//! * **системный хэндлер** — XDG Desktop Portal `GlobalShortcuts` (Wayland
//!   без XWayland): комбинации регистрируются в композиторе;
//! * **опрос клавиатуры** (Windows, Linux/X11, `device_query`, 20 мс) —
//!   точность ≪ 0.1 с, порог проекта.
//!
//! Формат комбинаций — `Ctrl+Alt+1` (см. docs/schema.md → «Флаг»).
//!
//! Модуль [`apm`] — перехват клавиатуры и мыши для записи APM.

pub mod apm;
mod poll;
pub mod portal;
mod xgrab;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use thiserror::Error;
use tokio::sync::mpsc;

#[derive(Debug, Error)]
pub enum HotkeyError {
    #[error("некорректная комбинация '{0}'")]
    BadCombo(String),
    #[error("хоткеи недоступны: ни один способ не поддерживается")]
    Unsupported,
    #[error("системный хэндлер хоткеев: {0}")]
    Portal(String),
    #[error("XGrabKey: {0}")]
    XGrab(String),
}

type Result<T> = std::result::Result<T, HotkeyError>;

// ---------------------------------------------------------------------------
// Клавиши и комбинации
// ---------------------------------------------------------------------------

/// Клавиша в терминах проекта (не зависит от ОС).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Control,
    Alt,
    Shift,
    Super,
    Char(char),
    Digit(u8),
    F(u8),
    Escape,
    Space,
    Enter,
    Tab,
    Backspace,
    Minus,
    Equal,
    Comma,
    Period,
    Slash,
    Grave,
}

/// Комбинация: модификаторы + одна клавиша.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
    pub key: Key,
}

/// Разбирает комбинацию вида `Ctrl+Alt+1` (регистр не важен).
///
/// Модификаторы: `Ctrl`, `Alt`, `Shift`, `Super` (синонимы `Win`, `Meta`, `Cmd`).
/// Клавиша: буква, цифра, `F1`–`F20` или имя (`Escape`, `Space`, `Enter`, `Tab`,
/// `Backspace`, `Minus`, `Equal`, `Comma`, `Period`, `Slash`, `Grave`).
pub fn parse_combo(input: &str) -> Result<Combo> {
    let mut combo = Combo {
        ctrl: false,
        alt: false,
        shift: false,
        super_key: false,
        key: Key::Escape,
    };
    let mut key: Option<Key> = None;
    for raw in input.split('+') {
        let token = raw.trim().to_lowercase();
        match token.as_str() {
            "ctrl" | "control" => combo.ctrl = true,
            "alt" => combo.alt = true,
            "shift" => combo.shift = true,
            "super" | "win" | "meta" | "cmd" => combo.super_key = true,
            "" => return Err(HotkeyError::BadCombo(input.into())),
            _ => {
                if key.is_some() {
                    return Err(HotkeyError::BadCombo(input.into()));
                }
                key = Some(parse_key(&token).ok_or_else(|| HotkeyError::BadCombo(input.into()))?);
            }
        }
    }
    combo.key = key.ok_or_else(|| HotkeyError::BadCombo(input.into()))?;
    Ok(combo)
}

fn parse_key(token: &str) -> Option<Key> {
    match token {
        "escape" | "esc" => return Some(Key::Escape),
        "space" => return Some(Key::Space),
        "enter" | "return" => return Some(Key::Enter),
        "tab" => return Some(Key::Tab),
        "backspace" => return Some(Key::Backspace),
        "minus" | "-" => return Some(Key::Minus),
        "equal" | "=" => return Some(Key::Equal),
        "comma" | "," => return Some(Key::Comma),
        "period" | "." => return Some(Key::Period),
        "slash" | "/" => return Some(Key::Slash),
        "grave" | "`" | "~" => return Some(Key::Grave),
        _ => {}
    }
    if let Some(n) = token.strip_prefix('f').and_then(|r| r.parse::<u8>().ok()) {
        if (1..=20).contains(&n) {
            return Some(Key::F(n));
        }
    }
    let mut chars = token.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() => Some(Key::Char(c.to_ascii_lowercase())),
        (Some(c), None) if c.is_ascii_digit() => Some(Key::Digit(c as u8 - b'0')),
        _ => None,
    }
}

/// Нажата ли комбинация (все её клавиши) — используется бэкендом опроса.
pub fn combo_pressed(combo: &Combo, pressed: &HashSet<Key>) -> bool {
    let mut keys = HashSet::new();
    if combo.ctrl {
        keys.insert(Key::Control);
    }
    if combo.alt {
        keys.insert(Key::Alt);
    }
    if combo.shift {
        keys.insert(Key::Shift);
    }
    if combo.super_key {
        keys.insert(Key::Super);
    }
    keys.insert(combo.key);
    keys.iter().all(|k| pressed.contains(k))
}

/// Ищет конфликты: одинаковые комбинации у разных флагов.
pub fn find_conflicts(bindings: &[(String, Combo)]) -> Vec<(String, String)> {
    let mut conflicts = Vec::new();
    for (i, (id_a, combo_a)) in bindings.iter().enumerate() {
        for (id_b, combo_b) in bindings.iter().skip(i + 1) {
            if combo_a == combo_b {
                conflicts.push((id_a.clone(), id_b.clone()));
            }
        }
    }
    conflicts
}

// ---------------------------------------------------------------------------
// Движок
// ---------------------------------------------------------------------------

/// Событие срабатывания хоткея: id флага из `config.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub flag_id: String,
}

/// Способ перехвата хоткеев на текущей платформе/сессии.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySupport {
    /// Прямой опрос клавиатуры (Windows, Linux/X11).
    Global,
    /// Пассивный захват X-сервера (Linux: X11 и XWayland) — как у Guake.
    XGrab,
    /// Системный хэндлер: XDG Desktop Portal `GlobalShortcuts` (Wayland).
    Portal,
    /// Ни один способ недоступен.
    None,
}

/// Определяет способ перехвата хоткеев.
///
/// На Linux первичен XGrabKey (механизм Guake: работает через XWayland и без
/// регистрации в DE), затем портал (Wayland без XWayland); Windows — прямой
/// опрос. `ST_HOTKEYS_FORCE=1` принудительно включает опрос (отладка).
pub fn support() -> HotkeySupport {
    if std::env::var("ST_HOTKEYS_FORCE").ok().as_deref() == Some("1") {
        return HotkeySupport::Global;
    }
    if cfg!(windows) {
        return HotkeySupport::Global;
    }
    if std::env::var("DISPLAY").is_ok() && xgrab::available() {
        return HotkeySupport::XGrab;
    }
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|v| v == "wayland")
            .unwrap_or(false);
    if wayland {
        HotkeySupport::Portal
    } else if std::env::var("DISPLAY").is_ok() {
        HotkeySupport::Global
    } else {
        HotkeySupport::None
    }
}

/// Хэндл движка; остановка — `stop()` или drop.
pub struct HotkeyEngine {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl HotkeyEngine {
    /// Останавливает движок и дожидается завершения потока.
    pub fn stop(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for HotkeyEngine {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// Запускает движок хоткеев.
///
/// `bindings` — пары (id флага, комбинация). `app_id` — идентификатор
/// приложения (tauri identifier): нужен, чтобы на KDE назначить клавиши
/// через KGlobalAccel (бэкенд портала там игнорирует preferred_trigger).
/// Срабатывание — по фронту (комбинация стала нажатой); при удержании
/// повторов нет. На Wayland комбинации регистрируются в системном хэндлере
/// и работают глобально, включая фуллскрин-игры (решает композитор).
pub fn start(
    bindings: Vec<(String, Combo)>,
    app_id: Option<String>,
) -> Result<(HotkeyEngine, mpsc::UnboundedReceiver<KeyEvent>)> {
    if bindings.is_empty() {
        return Err(HotkeyError::BadCombo("нет привязок".into()));
    }
    if let Some((a, b)) = find_conflicts(&bindings).first() {
        return Err(HotkeyError::BadCombo(format!(
            "конфликт хоткеев: флаги '{a}' и '{b}'"
        )));
    }

    let (tx, rx) = mpsc::unbounded_channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();

    let join = match support() {
        HotkeySupport::Global => std::thread::spawn(move || {
            poll::run(bindings, tx, stop_thread);
        }),
        HotkeySupport::XGrab => {
            let (ready_tx, ready_rx) = std::sync::mpsc::channel();
            let join = std::thread::spawn(move || {
                if let Err(e) = xgrab::run(bindings, tx, stop_thread, ready_tx) {
                    eprintln!("[st-hotkeys] XGrabKey: {e}");
                }
            });
            // Захват быстрый и без диалогов — если не готов за 5 с, что-то не так.
            match ready_rx.recv_timeout(Duration::from_secs(5)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    stop.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = join.join();
                    return Err(e);
                }
                Err(_) => {
                    stop.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = join.join();
                    return Err(HotkeyError::XGrab("таймаут инициализации".into()));
                }
            }
            join
        }
        HotkeySupport::Portal => {
            let (ready_tx, ready_rx) = std::sync::mpsc::channel();
            let join = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                match rt {
                    Ok(rt) => {
                        let result =
                            rt.block_on(portal::run(bindings, app_id, tx, stop_thread, ready_tx));
                        if let Err(e) = result {
                            eprintln!("[st-hotkeys] портал: {e}");
                        }
                    }
                    Err(e) => {
                        eprintln!("[st-hotkeys] runtime: {e}");
                    }
                }
            });
            // Ждём регистрации; диалог подтверждения может блокировать — тогда
            // продолжаем в фоне (регистрация завершится после ответа пользователя).
            match ready_rx.recv_timeout(Duration::from_secs(30)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    stop.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = join.join();
                    return Err(HotkeyError::Portal(e));
                }
                Err(_) => {}
            }
            join
        }
        HotkeySupport::None => return Err(HotkeyError::Unsupported),
    };

    Ok((
        HotkeyEngine {
            stop,
            join: Some(join),
        },
        rx,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_modifiers_and_key() {
        let c = parse_combo("Ctrl+Alt+1").unwrap();
        assert!(c.ctrl && c.alt && !c.shift && !c.super_key);
        assert_eq!(c.key, Key::Digit(1));

        let c = parse_combo("shift+f5").unwrap();
        assert!(c.shift && !c.ctrl);
        assert_eq!(c.key, Key::F(5));

        let c = parse_combo("Super+~").unwrap();
        assert!(c.super_key);
        assert_eq!(c.key, Key::Grave);

        let c = parse_combo("Ctrl+Alt+M").unwrap();
        assert_eq!(c.key, Key::Char('m'));
    }

    #[test]
    fn parse_rejects_bad_combos() {
        assert!(parse_combo("").is_err());
        assert!(parse_combo("Ctrl+Alt").is_err()); // нет клавиши
        assert!(parse_combo("Ctrl+Alt+A+B").is_err()); // две клавиши
        assert!(parse_combo("Ctrl+Nope").is_err());
    }

    #[test]
    fn combo_matching() {
        let combo = parse_combo("Ctrl+Alt+1").unwrap();
        let pressed: HashSet<Key> = [Key::Control, Key::Alt, Key::Digit(1)]
            .into_iter()
            .collect();
        assert!(combo_pressed(&combo, &pressed));
        let missing_alt: HashSet<Key> = [Key::Control, Key::Digit(1)].into_iter().collect();
        assert!(!combo_pressed(&combo, &missing_alt));
    }

    #[test]
    fn conflict_detection() {
        let a = ("kill".to_string(), parse_combo("Ctrl+1").unwrap());
        let b = ("bug".to_string(), parse_combo("ctrl+1").unwrap());
        let c = ("funny".to_string(), parse_combo("Ctrl+2").unwrap());
        assert_eq!(find_conflicts(&[a.clone(), b.clone(), c.clone()]).len(), 1);
        assert!(find_conflicts(&[a, c]).is_empty());
    }
}
