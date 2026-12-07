// stream-tracker: точка входа Tauri-приложения.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    stream_tracker_app_lib::run();
}
