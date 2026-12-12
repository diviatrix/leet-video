use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
}

fn tmp_path(dest: &Path) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".part.{}.{}", std::process::id(), n));
    dest.with_file_name(name)
}

pub async fn download<F>(url: &str, dest: &Path, mut on_progress: F) -> Result<(), String>
where
    F: FnMut(DownloadProgress),
{
    let mut last_err = String::new();
    for attempt in 0..3u32 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        match try_once(url, dest, &mut on_progress).await {
            Ok(()) => return Ok(()),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

async fn try_once<F>(url: &str, dest: &Path, on_progress: &mut F) -> Result<(), String>
where
    F: FnMut(DownloadProgress),
{
    if dest.is_file() {
        on_progress(DownloadProgress {
            received: 1,
            total: 1,
        });
        return Ok(());
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("download failed: {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let tmp = tmp_path(dest);
    let mut file = std::fs::File::create(&tmp).map_err(|e| format!("{tmp:?}: {e}"))?;
    let mut received: u64 = 0;
    let mut last_emit = Instant::now();
    use std::io::Write as _;
    loop {
        let chunk = tokio::time::timeout(Duration::from_secs(60), resp.chunk())
            .await
            .map_err(|_| format!("download stalled: {url}"))?
            .map_err(|e| e.to_string())?;
        let Some(chunk) = chunk else { break };
        file.write_all(&chunk)
            .map_err(|e| format!("{tmp:?}: {e}"))?;
        received += chunk.len() as u64;
        if last_emit.elapsed().as_millis() >= 200 {
            on_progress(DownloadProgress { received, total });
            last_emit = Instant::now();
        }
    }
    drop(file);
    match std::fs::rename(&tmp, dest) {
        Ok(()) => {}
        Err(e) => {
            let lost = dest.is_file();
            let _ = std::fs::remove_file(&tmp);
            if !lost {
                return Err(format!("{dest:?}: {e}"));
            }
        }
    }
    on_progress(DownloadProgress { received, total });
    Ok(())
}
