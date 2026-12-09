use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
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
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("download failed: {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| format!("{tmp:?}: {e}"))?;
    let mut received: u64 = 0;
    let mut last_emit = Instant::now();
    use std::io::Write as _;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk)
            .map_err(|e| format!("{tmp:?}: {e}"))?;
        received += chunk.len() as u64;
        if last_emit.elapsed().as_millis() >= 200 {
            on_progress(DownloadProgress { received, total });
            last_emit = Instant::now();
        }
    }
    drop(file);
    std::fs::rename(&tmp, dest).map_err(|e| format!("{dest:?}: {e}"))?;
    on_progress(DownloadProgress { received, total });
    Ok(())
}
