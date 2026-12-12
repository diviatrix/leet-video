use crate::*;

fn chat_monitor_size(app: &AppHandle) -> (f64, f64) {
    match app.primary_monitor() {
        Ok(Some(m)) => {
            let size = m.size();
            let scale = m.scale_factor();
            (
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            )
        }
        _ => (1920.0, 1080.0),
    }
}

fn open_chat_window(app: &AppHandle, cfg: &st_core::ChatConfig) -> Result<(), AppError> {
    let (sw, sh) = chat_monitor_size(app);
    let x = cfg.x * sw;
    let y = cfg.y * sh;
    let w = (cfg.w * sw).max(160.0);
    let h = (cfg.h * sh).max(120.0);
    let apply = |win: &tauri::WebviewWindow| -> Result<(), AppError> {
        win.set_position(tauri::LogicalPosition::new(x, y))
            .map_err(err)?;
        win.set_size(tauri::LogicalSize::new(w, h)).map_err(err)?;
        Ok(())
    };
    if let Some(win) = app.get_webview_window("chat") {
        apply(&win)?;
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    let win = tauri::webview::WebviewWindowBuilder::new(
        app,
        "chat",
        tauri::WebviewUrl::App("/chat.html".into()),
    )
    .title("LeetVideo Chat")
    .inner_size(w, h)
    .position(x, y)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .resizable(true)
    .skip_taskbar(true)
    .build()
    .map_err(err)?;
    let _ = win.show();
    let _ = win.set_focus();
    apply(&win)
}

fn close_chat_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("chat") {
        let _ = win.close();
    }
}

fn stop_chat(app: &AppHandle) {
    if let Some(task) = app.state::<AppState>().chat_task.lock().unwrap().take() {
        task.abort();
    }
}

fn start_chat(app: &AppHandle) -> Result<(), AppError> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    let channel = cfg.channel.trim().to_string();
    if channel.is_empty() {
        return Err("chat channel is empty".into());
    }
    stop_chat(app);
    let handle = tauri::async_runtime::spawn({
        let app = app.clone();
        async move {
            let (tx, mut rx) = tokio::sync::mpsc::channel::<st_chat::ChatMessage>(256);
            let runner = st_chat::run_chat(cfg.platform, channel, tx);
            tokio::pin!(runner);
            loop {
                tokio::select! {
                    res = &mut runner => {
                        if let Err(e) = res {
                            let _ = app.emit("chat-error", e.to_string());
                        }
                        break;
                    }
                    maybe = rx.recv() => match maybe {
                        Some(msg) => {
                            let _ = app.emit("chat-message", msg);
                        }
                        None => break,
                    },
                }
            }
        }
    });
    *app.state::<AppState>().chat_task.lock().unwrap() = Some(handle);
    Ok(())
}

pub(crate) fn apply_chat_window(app: &AppHandle, cfg: &st_core::ChatConfig) {
    if app.get_webview_window("chat").is_none() {
        return;
    }
    if let Err(e) = open_chat_window(app, cfg) {
        let _ = app.emit("chat-error", e);
    }
    if cfg.channel.trim().is_empty() {
        stop_chat(app);
    } else if let Err(e) = start_chat(app) {
        let _ = app.emit("chat-error", e);
    }
}

pub(crate) fn chat_stream_started(app: &AppHandle) -> Result<(), AppError> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    if !cfg.enabled {
        return Ok(());
    }
    if cfg.channel.trim().is_empty() {
        return Err("chat channel is empty".into());
    }
    open_chat_window(app, &cfg)?;
    start_chat(app)?;
    *app.state::<AppState>().chat_auto_opened.lock().unwrap() = true;
    Ok(())
}

pub(crate) fn chat_stream_stopped(app: &AppHandle) {
    let auto = std::mem::replace(
        &mut *app.state::<AppState>().chat_auto_opened.lock().unwrap(),
        false,
    );
    if auto {
        stop_chat(app);
        close_chat_window(app);
    }
}

#[tauri::command]
pub fn chat_overlay_open(app: AppHandle) -> Result<(), AppError> {
    let cfg = app.state::<AppState>().config.lock().unwrap().chat.clone();
    open_chat_window(&app, &cfg)?;
    if !cfg.channel.trim().is_empty() {
        start_chat(&app)?;
    }
    Ok(())
}

#[tauri::command]
pub fn chat_overlay_close(app: AppHandle) -> Result<(), AppError> {
    stop_chat(&app);
    close_chat_window(&app);
    *app.state::<AppState>().chat_auto_opened.lock().unwrap() = false;
    Ok(())
}
