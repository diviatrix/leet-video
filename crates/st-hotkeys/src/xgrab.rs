//! XGrabKey-бэкенд: пассивный захват клавиш у X-сервера — тот же механизм,
//! что у Guake (libkeybinder). Никакой регистрации в DE и диалогов:
//! комбинация из config.json захватывается сразу при старте.
//!
//! На Wayland-сессии работает через XWayland (KWin исполняет глобальные
//! захваты XWayland-клиентов — проверено на Guake), на X11 — нативно.
//!
//! Захват идёт по коду физической клавиши, поэтому раскладка (en/ru) на
//! срабатывание не влияет.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, Keycode, Keysym, ModMask};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

use crate::{Combo, HotkeyError, Key, KeyEvent, Result};

/// Доступен ли X-сервер (XWayland или X11) — захватывать клавиши есть где.
pub(crate) fn available() -> bool {
    x11rb::connect(None).is_ok()
}

/// Запуск: захватывает все комбинации и слушает нажатия до `stop`.
///
/// `ready` — одноразовый сигнал: захват завершён (Ok) или ошибка.
pub(crate) fn run(
    bindings: Vec<(String, Combo)>,
    tx: mpsc::UnboundedSender<KeyEvent>,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<()>>,
) -> Result<()> {
    let (conn, screen_num) = x11rb::connect(None)
        .map_err(|e| HotkeyError::XGrab(format!("X-сервер недоступен: {e}")))?;
    let root = conn.setup().roots[screen_num].root;

    // (код клавиши, биты модификаторов, id флага) — для сопоставления событий.
    let mut grabs: Vec<(Keycode, u16, String)> = Vec::new();
    for (flag_id, combo) in &bindings {
        let keycode = resolve_keycode(&conn, combo.key)
            .map_err(|e| HotkeyError::XGrab(format!("флаг '{flag_id}': {e}")))?;
        let mods = combo_mods(combo);
        // CapsLock/NumLock не должны гасить срабатывание (рецепт libkeybinder).
        let lock_variants = [
            0u16,
            ModMask::LOCK.bits(),
            ModMask::M2.bits(),
            ModMask::LOCK.bits() | ModMask::M2.bits(),
        ];
        for lock in lock_variants {
            conn.grab_key(
                true,
                root,
                ModMask::from(mods | lock),
                keycode,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .map_err(|e| HotkeyError::XGrab(format!("grab_key: {e}")))?;
        }
        grabs.push((keycode, mods, flag_id.clone()));
        eprintln!("[st-hotkeys] XGrabKey: '{flag_id}' → {}", fmt_combo(combo));
    }
    conn.flush()
        .map_err(|e| HotkeyError::XGrab(format!("XFlush: {e}")))?;
    let _ = ready.send(Ok(()));

    // Слушаем KeyPress до stop; авто-повтор (удержание) отсекаем дребезгом.
    let mods_mask =
        ModMask::SHIFT.bits() | ModMask::CONTROL.bits() | ModMask::M1.bits() | ModMask::M4.bits();
    let mut last: Option<(Keycode, u32)> = None;
    while !stop.load(Ordering::SeqCst) {
        match conn.poll_for_event() {
            Ok(Some(Event::KeyPress(ev))) => {
                if let Some((lk, lt)) = last {
                    if lk == ev.detail && ev.time.wrapping_sub(lt) < 250 {
                        continue;
                    }
                }
                last = Some((ev.detail, ev.time));
                let state = ev.state.bits();
                for (keycode, mods, flag_id) in &grabs {
                    if *keycode == ev.detail && state & mods_mask == *mods {
                        if tx
                            .send(KeyEvent {
                                flag_id: flag_id.clone(),
                            })
                            .is_err()
                        {
                            return Ok(());
                        }
                        break;
                    }
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(HotkeyError::XGrab(format!("ошибка событий: {e}"))),
        }
    }
    // Освобождаем захваты — клавиши возвращаются системе.
    for (keycode, _, _) in &grabs {
        let _ = conn.ungrab_key(*keycode, root, ModMask::ANY);
    }
    let _ = conn.flush();
    Ok(())
}

/// Биты модификаторов комбинации (Alt = Mod1, Super = Mod4).
fn combo_mods(combo: &Combo) -> u16 {
    let mut mods = 0u16;
    if combo.shift {
        mods |= ModMask::SHIFT.bits();
    }
    if combo.ctrl {
        mods |= ModMask::CONTROL.bits();
    }
    if combo.alt {
        mods |= ModMask::M1.bits();
    }
    if combo.super_key {
        mods |= ModMask::M4.bits();
    }
    mods
}

/// Код физической клавиши по символу: ищем в карте клавиатуры X-сервера
/// (в обеих регистрах — карта может отдавать и 'm', и 'M').
fn resolve_keycode(conn: &RustConnection, key: Key) -> std::result::Result<Keycode, String> {
    let keysym = key_to_keysym(key).ok_or_else(|| "неподдерживаемая клавиша".to_string())?;
    let setup = conn.setup();
    let first = setup.min_keycode;
    let count = setup.max_keycode - setup.min_keycode + 1;
    let map = conn
        .get_keyboard_mapping(first, count)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let per = map.keysyms_per_keycode.max(1) as usize;
    let upper = if (0x61..=0x7A).contains(&keysym) || (0x41..=0x5A).contains(&keysym) {
        keysym ^ 0x20
    } else {
        keysym
    };
    for want in [keysym, upper] {
        if let Some(pos) = map.keysyms.iter().position(|&s| s == want) {
            return Ok(first + (pos / per) as u8);
        }
    }
    Err(format!(
        "клавиша не найдена в раскладке X-сервера (keysym {keysym:#x})"
    ))
}

/// Символ клавиши по терминам проекта (коды X11 keysym).
fn key_to_keysym(key: Key) -> Option<Keysym> {
    Some(match key {
        Key::Char(c) if c.is_ascii_alphabetic() => c.to_ascii_lowercase() as u32,
        Key::Digit(d) if d <= 9 => u32::from(b'0') + u32::from(d),
        Key::F(n) if (1..=20).contains(&n) => 0xFFBE + u32::from(n) - 1,
        Key::Escape => 0xFF1B,
        Key::Space => 0x20,
        Key::Enter => 0xFF0D,
        Key::Tab => 0xFF09,
        Key::Backspace => 0xFF08,
        Key::Minus => 0x2D,
        Key::Equal => 0x3D,
        Key::Comma => 0x2C,
        Key::Period => 0x2E,
        Key::Slash => 0x2F,
        Key::Grave => 0x60,
        // модификаторы как основная клавиша не используются
        _ => return None,
    })
}

/// Текстовое имя комбинации для лога: `Ctrl+Alt+m`.
fn fmt_combo(combo: &Combo) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if combo.ctrl {
        parts.push("Ctrl");
    }
    if combo.alt {
        parts.push("Alt");
    }
    if combo.shift {
        parts.push("Shift");
    }
    if combo.super_key {
        parts.push("Super");
    }
    let key = match combo.key {
        Key::Char(c) => c.to_string(),
        Key::Digit(d) => d.to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Escape => "Esc".into(),
        Key::Space => "Space".into(),
        Key::Enter => "Enter".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Backspace".into(),
        Key::Minus => "-".into(),
        Key::Equal => "=".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::Slash => "/".into(),
        Key::Grave => "`".into(),
        other => format!("{other:?}"),
    };
    let mut s = parts.join("+");
    if !s.is_empty() {
        s.push('+');
    }
    s.push_str(&key);
    s
}
