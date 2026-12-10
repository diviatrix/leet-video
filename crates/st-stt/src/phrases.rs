use crate::wav;

pub const MIN_PHRASE_SECS: f64 = 0.3;
pub const MAX_PHRASE_SECS: f64 = 60.0;

pub fn detect_phrases(samples: &[f32], pause_secs: f64) -> Vec<(f64, f64)> {
    let phrases = detect_in_file(samples);
    merge_by_pause(phrases, pause_secs.max(0.1))
        .into_iter()
        .flat_map(split_long)
        .filter(|(s, e)| e - s >= MIN_PHRASE_SECS)
        .collect()
}

fn detect_in_file(samples: &[f32]) -> Vec<(f64, f64)> {
    const RATE: f64 = wav::RATE as f64;
    const FRAME: usize = 800;
    let mut rms: Vec<f64> = Vec::with_capacity(samples.len() / FRAME + 1);
    for chunk in samples.chunks(FRAME) {
        let sum: f64 = chunk.iter().map(|s| (*s as f64) * (*s as f64)).sum();
        rms.push((sum / chunk.len() as f64).sqrt());
    }
    if rms.is_empty() {
        return Vec::new();
    }
    let mut sorted = rms.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95 = sorted[(sorted.len() * 95 / 100).min(sorted.len() - 1)];
    let threshold = (0.05 * p95).max(1e-4);
    if p95 < 1e-3 {
        return Vec::new();
    }
    let mut phrases: Vec<(f64, f64)> = Vec::new();
    let mut start: Option<usize> = None;
    for (i, r) in rms.iter().enumerate() {
        if *r >= threshold {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            phrases.push((
                s as f64 * FRAME as f64 / RATE,
                i as f64 * FRAME as f64 / RATE,
            ));
        }
    }
    if let Some(s) = start {
        phrases.push((s as f64 * FRAME as f64 / RATE, samples.len() as f64 / RATE));
    }
    phrases
}

fn merge_by_pause(phrases: Vec<(f64, f64)>, pause_secs: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (s, e) in phrases {
        if let Some(last) = out.last_mut() {
            if s - last.1 < pause_secs {
                last.1 = e;
                continue;
            }
        }
        out.push((s, e));
    }
    out
}

fn split_long((start, end): (f64, f64)) -> Vec<(f64, f64)> {
    if end - start <= MAX_PHRASE_SECS {
        return vec![(start, end)];
    }
    let mid = start + (end - start) / 2.0;
    let mut out = Vec::new();
    for piece in split_long((start, mid)) {
        out.push(piece);
    }
    for piece in split_long((mid, end)) {
        out.push(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst(from: f64, to: f64) -> Vec<f32> {
        let n = ((to - from) * wav::RATE as f64) as usize;
        vec![0.3; n]
    }
    fn silence(secs: f64) -> Vec<f32> {
        vec![0.0; (secs * wav::RATE as f64) as usize]
    }

    #[test]
    fn pause_divides_phrases() {
        let mut samples = burst(0.0, 5.0);
        samples.extend(silence(2.0));
        samples.extend(burst(0.0, 4.0));
        let phrases = detect_phrases(&samples, 1.2);
        assert_eq!(phrases.len(), 2);
        assert!((phrases[0].0 - 0.0).abs() < 0.1);
        assert!((phrases[0].1 - 5.0).abs() < 0.1);
        assert!((phrases[1].0 - 7.0).abs() < 0.1);
        assert!((phrases[1].1 - 11.0).abs() < 0.1);
    }

    #[test]
    fn small_pause_keeps_one_phrase() {
        let mut samples = burst(0.0, 5.0);
        samples.extend(silence(0.5));
        samples.extend(burst(0.0, 4.0));
        let phrases = detect_phrases(&samples, 1.2);
        assert_eq!(phrases.len(), 1);
    }

    #[test]
    fn threshold_is_configurable() {
        let mut samples = burst(0.0, 5.0);
        samples.extend(silence(1.0));
        samples.extend(burst(0.0, 4.0));
        assert_eq!(detect_phrases(&samples, 0.5).len(), 2);
        assert_eq!(detect_phrases(&samples, 1.5).len(), 1);
    }

    #[test]
    fn blips_are_dropped() {
        let mut samples = silence(1.0);
        samples.extend(burst(0.0, 0.2));
        samples.extend(silence(1.0));
        assert!(detect_phrases(&samples, 1.2).is_empty());
    }

    #[test]
    fn long_speech_is_capped() {
        let samples = burst(0.0, 150.0);
        let phrases = detect_phrases(&samples, 1.2);
        assert!(phrases.len() >= 3);
        for (s, e) in &phrases {
            assert!(e - s <= MAX_PHRASE_SECS + 0.1, "{s}-{e}");
        }
    }

    #[test]
    fn silence_only_yields_nothing() {
        assert!(detect_phrases(&silence(10.0), 1.2).is_empty());
    }
}
