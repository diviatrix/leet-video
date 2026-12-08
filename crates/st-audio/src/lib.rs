use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use tokio::sync::mpsc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("audio backend unavailable: {0}")]
    Backend(String),

    #[error("microphone not found: {0}")]
    DeviceNotFound(String),

    #[error("failed to open the microphone: {0}")]
    Open(String),
}

pub struct MicCapture {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub struct PeakWindow {
    peak: f32,
}

impl PeakWindow {
    pub fn new() -> Self {
        Self { peak: 0.0 }
    }

    pub fn push(&mut self, v: f32) {
        self.peak = self.peak.max(v.abs());
    }

    pub fn take(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }
}

impl Default for PeakWindow {
    fn default() -> Self {
        Self::new()
    }
}

pub fn start_capture(
    device_id: &str,
) -> Result<(MicCapture, mpsc::UnboundedReceiver<f32>), AudioError> {
    let (tx, rx) = mpsc::unbounded_channel();
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_in_thread = stop.clone();
    let device = device_id.to_string();
    let join = std::thread::Builder::new()
        .name("st-audio-mic".into())
        .spawn(move || platform::capture_loop(&device, &stop_in_thread, &tx, &ready_tx))
        .map_err(|e| AudioError::Backend(e.to_string()))?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok((
            MicCapture {
                stop,
                join: Some(join),
            },
            rx,
        )),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(AudioError::Backend("capture thread stopped".into())),
    }
}

#[cfg(target_os = "linux")]
#[path = "platform/linux.rs"]
mod platform;

#[cfg(target_os = "windows")]
#[path = "platform/windows.rs"]
mod platform;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod platform {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::SyncSender;

    use tokio::sync::mpsc::UnboundedSender;

    use crate::{AudioDevice, AudioError};

    pub fn list_devices() -> Vec<AudioDevice> {
        Vec::new()
    }

    pub(crate) fn capture_loop(
        _device_id: &str,
        _stop: &AtomicBool,
        _tx: &UnboundedSender<f32>,
        ready: &SyncSender<Result<(), AudioError>>,
    ) {
        let _ = ready.send(Err(AudioError::Backend("unsupported platform".to_string())));
    }
}

pub use platform::list_devices;

#[cfg(test)]
mod tests {
    use super::PeakWindow;

    #[test]
    fn peak_window_tracks_max_abs_and_resets() {
        let mut w = PeakWindow::new();
        w.push(0.1);
        w.push(-0.7);
        w.push(0.3);
        assert_eq!(w.take(), 0.7);
        assert_eq!(w.take(), 0.0);
        w.push(-0.5);
        assert_eq!(w.take(), 0.5);
    }
}
