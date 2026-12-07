//! Системный хэндлер хоткеев: XDG Desktop Portal `GlobalShortcuts` (Wayland).
//!
//! Комбинации регистрируются в композиторе (KDE/GNOME/…), активация приходит
//! сигналами `Activated` — работает глобально, включая фуллскрин-игры.
//! Спецификация: `org.freedesktop.portal.GlobalShortcuts`.
//!
//! Триггерида — по XDG Shortcuts Spec (GTK-подобные, `<Control><Alt>1`),
//! см. `combo_to_trigger`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use tokio::sync::mpsc;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Str, Value};
use zbus::{Connection, Proxy};

use crate::{Combo, Key, KeyEvent};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";
const SESSION_IFACE: &str = "org.freedesktop.portal.Session";
const RESPONSE_POLL: Duration = Duration::from_secs(1);

type Result<T> = std::result::Result<T, String>;

/// Триггер комбинации по XDG Shortcuts Spec: модификаторы `CTRL`/`ALT`/`SHIFT`/`LOGO`
/// и xkbcommon-имя клавиши через `+`, например `CTRL+ALT+m`.
///
/// Эксперимент: `ST_TRIGGER_STYLE=kde` — вариант в Qt/KDE-формате.
pub fn combo_to_trigger(combo: &Combo) -> String {
    if std::env::var("ST_TRIGGER_STYLE").ok().as_deref() == Some("kde") {
        return combo_to_trigger_kde(combo);
    }
    let mut parts: Vec<String> = Vec::new();
    if combo.ctrl {
        parts.push("CTRL".into());
    }
    if combo.alt {
        parts.push("ALT".into());
    }
    if combo.shift {
        parts.push("SHIFT".into());
    }
    if combo.super_key {
        parts.push("LOGO".into());
    }
    parts.push(key_name(combo.key));
    parts.join("+")
}

fn combo_to_trigger_kde(combo: &Combo) -> String {
    let mut parts: Vec<String> = Vec::new();
    if combo.ctrl {
        parts.push("Ctrl".into());
    }
    if combo.alt {
        parts.push("Alt".into());
    }
    if combo.shift {
        parts.push("Shift".into());
    }
    if combo.super_key {
        parts.push("Meta".into());
    }
    let key = match combo.key {
        Key::Char(c) => c.to_ascii_uppercase().to_string(),
        Key::Digit(d) => d.to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Space => "Space".into(),
        Key::Enter => "Return".into(),
        Key::Escape => "Escape".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Backspace".into(),
        Key::Minus => "Minus".into(),
        Key::Equal => "Equal".into(),
        Key::Comma => "Comma".into(),
        Key::Period => "Period".into(),
        Key::Slash => "Slash".into(),
        Key::Grave => "QuoteLeft".into(),
        other => key_name(other),
    };
    parts.push(key);
    parts.join("+")
}

fn key_name(key: Key) -> String {
    // Имена — из xkbcommon-keysyms.h без префикса XKB_KEY_.
    match key {
        Key::Char(c) => c.to_string(),
        Key::Digit(d) => d.to_string(),
        Key::F(n) => format!("F{n}"),
        Key::Escape => "Escape".into(),
        Key::Space => "space".into(),
        Key::Enter => "Return".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "BackSpace".into(),
        Key::Minus => "minus".into(),
        Key::Equal => "equal".into(),
        Key::Comma => "comma".into(),
        Key::Period => "period".into(),
        Key::Slash => "slash".into(),
        Key::Grave => "grave".into(),
        Key::Control => "Control_L".into(),
        Key::Alt => "Alt_L".into(),
        Key::Shift => "Shift_L".into(),
        Key::Super => "Super_L".into(),
    }
}

fn token() -> String {
    // Допустимые символы элемента object path: [A-Za-z0-9_].
    format!("st{}", uuid::Uuid::new_v4().simple())
}

/// Регистрирует комбинации в системном хэндлере и транслирует активации.
///
/// `ready` — одноразовый сигнал о завершении регистрации (Ok) или ошибке.
/// `app_id` — идентификатор приложения (для KGlobalAccel: без него на KDE
/// клавиши остаются пустыми, см. `assign_kde_shortcuts`).
pub(crate) async fn run(
    bindings: Vec<(String, Combo)>,
    app_id: Option<String>,
    tx: mpsc::UnboundedSender<KeyEvent>,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<()>>,
) -> Result<()> {
    let conn = Connection::session()
        .await
        .map_err(|e| format!("D-Bus сессия недоступна: {e}"))?;

    // KDE: собственный путь через KGlobalAccel — без сессии портала и его
    // диалогов (так регистрируют хоткеи нативные KDE-приложения).
    if let Some(app_id) = &app_id {
        if kde_attach(&conn, app_id, &bindings, &tx).await {
            let _ = ready.send(Ok(()));
            while !stop.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            return Ok(());
        }
    }

    let unique = conn
        .unique_name()
        .map(|n| n.to_string())
        .unwrap_or_default();
    let sender = unique.trim_start_matches(':').replace('.', "_");

    // Подписываемся на Response ДО вызова (путь запроса предсказуем по токену).
    let handle_token = token();
    let request_path: OwnedObjectPath =
        format!("/org/freedesktop/portal/desktop/request/{sender}/{handle_token}")
            .try_into()
            .map_err(|e: zbus::zvariant::Error| e.to_string())?;
    let request_proxy = Proxy::new(&conn, DEST, request_path.clone(), REQUEST_IFACE)
        .await
        .map_err(|e| e.to_string())?;
    let mut responses = request_proxy
        .receive_signal("Response")
        .await
        .map_err(|e| e.to_string())?;

    // CreateSession
    let session_token = token();
    let gs = Proxy::new(&conn, DEST, PATH, IFACE)
        .await
        .map_err(|e| e.to_string())?;
    let options: HashMap<&str, Value> = HashMap::from([
        ("handle_token", Value::from(handle_token.as_str())),
        ("session_handle_token", Value::from(session_token.as_str())),
    ]);
    let _handle: OwnedObjectPath = gs
        .call("CreateSession", &(options,))
        .await
        .map_err(|e| format!("CreateSession: {e}"))?;

    let (code, results) = wait_response(&mut responses, &stop).await?;
    if code != 0 {
        let _ = ready.send(Err(format!("CreateSession отклонён (код {code})")));
        return Err(format!("CreateSession отклонён (код {code})"));
    }
    let session_handle = extract_string(&results, "session_handle")
        .ok_or_else(|| "нет session_handle в ответе".to_string())?;
    // В ответе session_handle ошибочно типизирован как 's' (документация
    // портала) — для вызовов нужен настоящий object path.
    let session_path: OwnedObjectPath = session_handle
        .as_str()
        .try_into()
        .map_err(|e: zbus::zvariant::Error| e.to_string())?;

    // BindShortcuts: id шортката = id флага, триггер по XDG Shortcuts Spec.
    let shortcuts: Vec<(String, HashMap<String, OwnedValue>)> = bindings
        .iter()
        .map(|(flag_id, combo)| {
            let props = HashMap::from([
                (
                    "description".to_string(),
                    OwnedValue::from(Str::from(format!("Флаг: {flag_id}"))),
                ),
                (
                    "preferred_trigger".to_string(),
                    OwnedValue::from(Str::from(combo_to_trigger(combo))),
                ),
            ]);
            (flag_id.clone(), props)
        })
        .collect();

    let bind_token = token();
    let bind_request_path: OwnedObjectPath =
        format!("/org/freedesktop/portal/desktop/request/{sender}/{bind_token}")
            .try_into()
            .map_err(|e: zbus::zvariant::Error| e.to_string())?;
    let bind_proxy = Proxy::new(&conn, DEST, bind_request_path.clone(), REQUEST_IFACE)
        .await
        .map_err(|e| e.to_string())?;
    let mut bind_responses = bind_proxy
        .receive_signal("Response")
        .await
        .map_err(|e| e.to_string())?;

    let bind_options: HashMap<&str, Value> =
        HashMap::from([("handle_token", Value::from(bind_token.as_str()))]);
    let _bound_handle: OwnedObjectPath = gs
        .call(
            "BindShortcuts",
            &(&session_path, shortcuts, "", bind_options),
        )
        .await
        .map_err(|e| format!("BindShortcuts: {e}"))?;

    // Ответ на BindShortcuts может ждать пользователя (диалог DE) — движок
    // не блокируем: логируем ответ в фоне, ready даём сразу.
    let stop_log = stop.clone();
    tokio::spawn(async move {
        if let Ok((code, bound)) = wait_response(&mut bind_responses, &stop_log).await {
            if code != 0 {
                eprintln!("[st-hotkeys] BindShortcuts отклонён (код {code})");
                return;
            }
            if let Some(list) = bound.get("shortcuts") {
                if let Ok(items) =
                    Vec::<(String, HashMap<String, OwnedValue>)>::try_from(list.clone())
                {
                    for (id, props) in &items {
                        let trigger =
                            extract_string(props, "trigger_description").unwrap_or_default();
                        eprintln!("[st-hotkeys] портал зарегистрировал: '{id}' → {trigger}");
                    }
                }
            }
        }
    });
    let _ = ready.send(Ok(()));

    // Активации: Activated(o session, s shortcut_id, t timestamp, a{sv}).
    let mut activations = gs
        .receive_signal("Activated")
        .await
        .map_err(|e| e.to_string())?;
    loop {
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(300)) => {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
            }
            msg = activations.next() => {
                let Some(msg) = msg else { break; }; // шина закрыта
                let Ok(body) = msg.body().deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>() else {
                    continue;
                };
                let (_session, shortcut_id, _ts, _opts) = body;
                if tx.send(KeyEvent { flag_id: shortcut_id }).is_err() {
                    break; // приёмник закрыт
                }
            }
        }
    }

    // Корректное закрытие сессии — композитор снимет регистрации.
    if let Ok(session_proxy) = Proxy::new(&conn, DEST, session_path.clone(), SESSION_IFACE).await {
        let _: std::result::Result<(), zbus::Error> = session_proxy.call("Close", &()).await;
    }
    Ok(())
}

/// Ждёт `org.freedesktop.portal.Request::Response` (u response, a{sv} results).
///
/// Диалог подтверждения DE может ждать ответа пользователя сколько угодно —
/// не умираем по таймауту, а ждём, пока жив наш stop-флаг (движок фоновый).
async fn wait_response(
    responses: &mut zbus::proxy::SignalStream<'_>,
    stop: &AtomicBool,
) -> Result<(u32, HashMap<String, OwnedValue>)> {
    loop {
        tokio::select! {
            _ = tokio::time::sleep(RESPONSE_POLL) => {
                if stop.load(Ordering::SeqCst) {
                    return Err("сессия хоткеев остановлена".into());
                }
            }
            msg = responses.next() => {
                let msg = msg.ok_or_else(|| "портал закрыл запрос без ответа".to_string())?;
                return msg
                    .body()
                    .deserialize::<(u32, HashMap<String, OwnedValue>)>()
                    .map_err(|e| format!("не удалось разобрать ответ портала: {e}"));
            }
        }
    }
}

fn extract_string(results: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    results
        .get(key)
        .cloned()
        .and_then(|v| String::try_from(v).ok())
}

/// Qt-код клавиш (Qt::Key | Qt::KeyboardModifier) для KGlobalAccel.
fn combo_to_qt_key(combo: &Combo) -> i32 {
    let mut key: i32 = match combo.key {
        Key::Char(c) => c.to_ascii_uppercase() as i32,
        Key::Digit(d) => (b'0' + d) as i32,
        Key::F(n) => 0x0100_0030 + (n as i32 - 1),
        Key::Escape => 0x0100_0000,
        Key::Tab => 0x0100_0001,
        Key::Backspace => 0x0100_0003,
        Key::Enter => 0x0100_0004,
        Key::Space => 0x20,
        Key::Minus => 0x2d,
        Key::Equal => 0x3d,
        Key::Comma => 0x2c,
        Key::Period => 0x2e,
        Key::Slash => 0x2f,
        Key::Grave => 0x60,
        Key::Control => 0x0100_0021,
        Key::Alt => 0x0100_0023,
        Key::Shift => 0x0100_0020,
        Key::Super => 0x0100_0022,
    };
    if combo.ctrl {
        key |= 0x0400_0000;
    }
    if combo.alt {
        key |= 0x0800_0000;
    }
    if combo.shift {
        key |= 0x0200_0000;
    }
    if combo.super_key {
        key |= 0x1000_0000;
    }
    key
}

/// Прямая работа с KGlobalAccel (KDE Plasma): регистрация хоткеев без
/// диалогов портала + подписка на сигналы срабатывания.
///
/// Бэкенд xdg-desktop-portal-kde игнорирует `preferred_trigger` и может
/// подвесить биндинг на невидимом диалоге; нативный же путь KDE (doRegister +
/// setShortcut + сигнал `globalShortcutPressed`) работает без диалогов и
/// немедленно. Возвращает false, если шина KGlobalAccel недоступна (не KDE) —
/// тогда используется путь через XDG-портал.
///
/// actionId = [componentUnique, componentFriendly, actionUnique,
/// actionFriendly] (проверено эмпирически).
async fn kde_attach(
    conn: &Connection,
    app_id: &str,
    bindings: &[(String, Combo)],
    tx: &mpsc::UnboundedSender<KeyEvent>,
) -> bool {
    let kg = match Proxy::new(
        conn,
        "org.kde.kglobalaccel",
        "/kglobalaccel",
        "org.kde.KGlobalAccel",
    )
    .await
    {
        Ok(kg) => kg,
        Err(_) => return false,
    };
    let component_path: OwnedObjectPath = match kg.call("getComponent", &(app_id,)).await {
        Ok(p) => p,
        Err(_) => return false,
    };
    let comp = match Proxy::new(
        conn,
        "org.kde.kglobalaccel",
        component_path,
        "org.kde.kglobalaccel.Component",
    )
    .await
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    // Имя компонента берём из свойства — не гадаем строки.
    let friendly: String = comp
        .get_property::<OwnedValue>("friendlyName")
        .await
        .ok()
        .and_then(|v| String::try_from(v).ok())
        .unwrap_or_else(|| app_id.to_string());

    for (flag_id, combo) in bindings {
        let action_id = vec![
            app_id.to_string(),
            friendly.clone(),
            flag_id.clone(),
            format!("Флаг: {flag_id}"),
        ];
        let key = combo_to_qt_key(combo);
        // doRegister создаёт/активирует действие (без диалогов), setShortcut
        // назначает клавишу из config.json.
        let _: std::result::Result<(), zbus::Error> =
            kg.call("doRegister", &(action_id.clone(),)).await;
        match kg
            .call::<_, _, (Vec<i32>,)>("setShortcut", &(action_id, vec![key], 1u32))
            .await
        {
            Ok(_) => eprintln!(
                "[st-hotkeys] KGlobalAccel: '{flag_id}' → {}",
                combo_to_trigger(combo)
            ),
            Err(e) => eprintln!("[st-hotkeys] KGlobalAccel: '{flag_id}' не назначен: {e}"),
        }
    }

    // Срабатывания приходят сигналом компонента — без участия портала.
    let mut signals = match comp.receive_signal("globalShortcutPressed").await {
        Ok(s) => s,
        Err(_) => return false,
    };
    eprintln!("[st-hotkeys] ожидание нажатий (KGlobalAccel)");
    let tx = tx.clone();
    tokio::spawn(async move {
        while let Some(msg) = signals.next().await {
            let Ok(body) = msg.body().deserialize::<(String, String, i64)>() else {
                continue;
            };
            let (_component, shortcut_id, _ts) = body;
            if tx
                .send(KeyEvent {
                    flag_id: shortcut_id,
                })
                .is_err()
            {
                break;
            }
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_combo;

    #[test]
    fn trigger_format_follows_xdg_spec() {
        let c = parse_combo("Ctrl+Alt+1").unwrap();
        assert_eq!(combo_to_trigger(&c), "CTRL+ALT+1");

        let c = parse_combo("Shift+F5").unwrap();
        assert_eq!(combo_to_trigger(&c), "SHIFT+F5");

        let c = parse_combo("Super+~").unwrap();
        assert_eq!(combo_to_trigger(&c), "LOGO+grave");

        let c = parse_combo("Ctrl+Alt+M").unwrap();
        assert_eq!(combo_to_trigger(&c), "CTRL+ALT+m");

        let c = parse_combo("Ctrl+Space").unwrap();
        assert_eq!(combo_to_trigger(&c), "CTRL+space");
    }
}
