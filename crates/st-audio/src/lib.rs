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
    use crate::{AudioDevice, AudioError};
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::SyncSender;
    use tokio::sync::mpsc::UnboundedSender;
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
pub fn window_rms(window: &[i16]) -> f32 {
    if window.is_empty() {
        return 0.0;
    }
    let sum: f64 = window
        .iter()
        .map(|&s| {
            let v = f64::from(s) / 32768.0;
            v * v
        })
        .sum();
    (sum / window.len() as f64).sqrt() as f32
}
pub fn pcm_rms_samples(pcm: &[i16], sample_rate: u32) -> Vec<st_core::MicSample> {
    if sample_rate == 0 || pcm.is_empty() {
        return Vec::new();
    }
    pcm.chunks(sample_rate as usize)
        .enumerate()
        .map(|(i, window)| st_core::MicSample {
            t: i as f64,
            l: window_rms(window),
        })
        .collect()
}
pub async fn analyze_media_loudness(
    ffmpeg: &std::path::Path,
    media: &std::path::Path,
    cancel: &AtomicBool,
) -> std::io::Result<Vec<st_core::MicSample>> {
    use tokio::io::AsyncReadExt;
    let mut child = tokio::process::Command::from(st_core::process::tool_command(ffmpeg))
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"])
        .arg(media)
        .args(["-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdout = child.stdout.take().expect("stdout piped");
    const RATE: usize = 8000;
    let mut pending: Vec<u8> = Vec::new();
    let mut window: Vec<i16> = Vec::with_capacity(RATE);
    let mut out: Vec<st_core::MicSample> = Vec::new();
    let mut buf = vec![0u8; 16_384];
    loop {
        if cancel.load(Ordering::SeqCst) {
            child.kill().await.ok();
            return Ok(out);
        }
        let n = stdout.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&buf[..n]);
        let usable = pending.len() - pending.len() % 2;
        for chunk in pending[..usable].chunks_exact(2) {
            window.push(i16::from_le_bytes([chunk[0], chunk[1]]));
            if window.len() >= RATE {
                out.push(st_core::MicSample {
                    t: out.len() as f64,
                    l: window_rms(&window),
                });
                window.clear();
            }
        }
        pending.drain(..usable);
    }
    if !window.is_empty() {
        out.push(st_core::MicSample {
            t: out.len() as f64,
            l: window_rms(&window),
        });
    }
    let _ = child.wait().await;
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::{pcm_rms_samples, window_rms, PeakWindow};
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
    #[test]
    fn window_rms_of_constant_amplitude() {
        let pcm = vec![16384i16; 8000];
        let l = window_rms(&pcm);
        assert!((l - 0.5).abs() < 0.001, "{l}");
        assert_eq!(window_rms(&[]), 0.0);
    }
    #[test]
    fn pcm_rms_samples_one_per_second() {
        let mut pcm = vec![16384i16; 8000];
        pcm.extend(std::iter::repeat_n(0i16, 12_000));
        let samples = pcm_rms_samples(&pcm, 8000);
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0].t, 0.0);
        assert_eq!(samples[1].t, 1.0);
        assert_eq!(samples[2].t, 2.0);
        assert!((samples[0].l - 0.5).abs() < 0.001);
        assert_eq!(samples[1].l, 0.0);
        assert!(pcm_rms_samples(&[], 8000).is_empty());
    }
}
