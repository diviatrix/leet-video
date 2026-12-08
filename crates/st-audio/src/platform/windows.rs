use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SizedSample};
use tokio::sync::mpsc::UnboundedSender;

use crate::{AudioDevice, AudioError, PeakWindow};

pub fn list_devices() -> Vec<AudioDevice> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for d in devices {
            if let Ok(name) = d.name() {
                out.push(AudioDevice {
                    id: name.clone(),
                    name,
                });
            }
        }
    }
    out
}

pub(crate) fn capture_loop(
    device_id: &str,
    stop: &AtomicBool,
    tx: &UnboundedSender<f32>,
    ready: &SyncSender<Result<(), AudioError>>,
) {
    let host = cpal::default_host();
    let device = if device_id.trim().is_empty() {
        host.default_input_device()
    } else {
        host.input_devices().ok().and_then(|devices| {
            devices
                .filter(|d| d.name().map(|n| n == device_id).unwrap_or(false))
                .next()
        })
    };
    let Some(device) = device else {
        let _ = ready.send(Err(AudioError::DeviceNotFound(device_id.to_string())));
        return;
    };
    let Ok(supported) = device.default_input_config() else {
        let _ = ready.send(Err(AudioError::Open("no default input config".into())));
        return;
    };
    let format = supported.sample_format();
    let config = supported.config();

    let window = Arc::new(Mutex::new((PeakWindow::new(), Instant::now())));
    let stream = match format {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, &config, tx.clone(), window.clone(), |s| s)
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, &config, tx.clone(), window.clone(), |s| {
                s as f32 / 32768.0
            })
        }
        SampleFormat::U16 => {
            build_stream::<u16>(&device, &config, tx.clone(), window.clone(), |s| {
                s as f32 / 32768.0 - 1.0
            })
        }
        _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
    };
    let stream = match stream {
        Ok(s) => s,
        Err(e) => {
            let _ = ready.send(Err(AudioError::Open(format!("{e:?}"))));
            return;
        }
    };
    if let Err(e) = stream.play() {
        let _ = ready.send(Err(AudioError::Open(format!("{e:?}"))));
        return;
    }
    let _ = ready.send(Ok(()));
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(stream);
}

fn build_stream<T: SizedSample + 'static>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    tx: UnboundedSender<f32>,
    window: Arc<Mutex<(PeakWindow, Instant)>>,
    convert: fn(T) -> f32,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mut guard = window.lock().unwrap();
            for s in data {
                guard.0.push(convert(*s));
            }
            if guard.1.elapsed() >= Duration::from_secs(1) {
                let _ = tx.send(guard.0.take());
                guard.1 = Instant::now();
            }
        },
        |_| {},
        None,
    )
}
