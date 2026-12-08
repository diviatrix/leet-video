use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use libpulse_binding as pulse;
use libpulse_simple_binding as psimple;
use pulse::callbacks::ListResult;
use pulse::context::{Context, FlagSet, State as ContextState};
use pulse::mainloop::standard::{IterateResult, Mainloop};
use pulse::sample::{Format, Spec};
use pulse::stream::Direction;
use tokio::sync::mpsc::UnboundedSender;

use crate::{AudioDevice, AudioError, PeakWindow};

const RATE: u32 = 16000;
const CHUNK_SAMPLES: usize = 320;

pub fn list_devices() -> Vec<AudioDevice> {
    let Some(mut mainloop) = Mainloop::new() else {
        return Vec::new();
    };
    let Some(mut context) = Context::new(&mainloop, "stream-tracker") else {
        return Vec::new();
    };
    if context.connect(None, FlagSet::NOFLAGS, None).is_err() {
        return Vec::new();
    }
    loop {
        match mainloop.iterate(false) {
            IterateResult::Success(_) => {}
            _ => return Vec::new(),
        }
        match context.get_state() {
            ContextState::Ready => break,
            ContextState::Failed | ContextState::Terminated => return Vec::new(),
            _ => {}
        }
    }

    let found = Arc::new(Mutex::new(Vec::<AudioDevice>::new()));
    let sink = found.clone();
    let op = context.introspect().get_source_info_list(move |info| {
        let ListResult::Item(i) = info else {
            return;
        };
        if i.monitor_of_sink.is_some() {
            return;
        }
        let id = i.name.as_ref().map(|s| s.to_string()).unwrap_or_default();
        if id.is_empty() {
            return;
        }
        let name = i
            .description
            .as_ref()
            .map(|s| s.to_string())
            .unwrap_or_else(|| id.clone());
        sink.lock().unwrap().push(AudioDevice { id, name });
    });
    while let IterateResult::Success(_) = mainloop.iterate(false) {
        if op.get_state() == pulse::operation::State::Done {
            break;
        }
    }
    drop(op);
    drop(context);
    drop(mainloop);
    Arc::try_unwrap(found)
        .map(|m| m.into_inner().unwrap_or_default())
        .unwrap_or_default()
}

pub(crate) fn capture_loop(
    device_id: &str,
    stop: &AtomicBool,
    tx: &UnboundedSender<f32>,
    ready: &SyncSender<Result<(), AudioError>>,
) {
    let spec = Spec {
        format: Format::S16NE,
        channels: 1,
        rate: RATE,
    };
    let dev = if device_id.trim().is_empty() {
        None
    } else {
        Some(device_id)
    };
    let stream = match psimple::Simple::new(
        None,
        "stream-tracker",
        Direction::Record,
        dev,
        "microphone-level",
        &spec,
        None,
        None,
    ) {
        Ok(s) => s,
        Err(e) => {
            let _ = ready.send(Err(AudioError::Open(format!("{e:?}"))));
            return;
        }
    };
    let _ = ready.send(Ok(()));

    let mut window = PeakWindow::new();
    let mut started = Instant::now();
    let mut buf = vec![0u8; CHUNK_SAMPLES * 2];
    while !stop.load(Ordering::Relaxed) {
        if stream.read(&mut buf).is_err() {
            break;
        }
        for chunk in buf.chunks_exact(2) {
            let v = i16::from_ne_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
            window.push(v);
        }
        if started.elapsed() >= Duration::from_secs(1) {
            let _ = tx.send(window.take());
            started = Instant::now();
        }
    }
}
