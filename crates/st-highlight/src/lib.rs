#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynSample {
    pub t: f64,
    pub d: f32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub context_secs: f64,
    pub min_separation_secs: f64,
    pub top_n: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            context_secs: 12.0,
            min_separation_secs: 60.0,
            top_n: 8,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub start: f64,
    pub end: f64,
    pub score: f32,
    pub sources: Vec<&'static str>,
}
const W_DYN: f32 = 0.55;
const W_SPEECH: f32 = 0.35;
const W_MARKER: f32 = 0.10;
const PEAK_MIN_Z: f32 = 0.25;
const MARKER_PEAK_Z: f32 = 1.5;
pub fn cue_density(cues: &[Cue], start: f64, end: f64) -> f32 {
    if end <= start {
        return 0.0;
    }
    let mut covered = 0.0;
    for c in cues {
        let lo = c.start.max(start);
        let hi = c.end.min(end);
        if hi > lo {
            covered += hi - lo;
        }
    }
    (covered / (end - start)).clamp(0.0, 1.0) as f32
}
fn exclaim_boost(cues: &[Cue], start: f64, end: f64) -> f32 {
    for c in cues {
        if c.end > start && c.start < end && (c.text.contains('!') || c.text.contains('?')) {
            return 0.25;
        }
    }
    0.0
}
fn pick_peaks(samples: &[DynSample]) -> Vec<(f64, f32)> {
    if samples.len() < 3 {
        return Vec::new();
    }
    let n = samples.len() as f32;
    let mean = samples.iter().map(|s| s.d as f64).sum::<f64>() / n as f64;
    let var = samples
        .iter()
        .map(|s| (s.d as f64 - mean).powi(2))
        .sum::<f64>()
        / n as f64;
    let sd = var.sqrt() as f32;
    let mut out = Vec::new();
    for i in 1..samples.len() - 1 {
        let d = samples[i].d;
        if d >= samples[i - 1].d && d >= samples[i + 1].d {
            let z = ((d - mean as f32) / sd.max(1e-6)).max(0.0);
            if z >= PEAK_MIN_Z {
                out.push((samples[i].t, z));
            }
        }
    }
    out
}
pub fn build_candidates(
    samples: &[DynSample],
    cues: &[Cue],
    markers: &[f64],
    opts: &Options,
) -> Vec<Candidate> {
    let duration = samples.last().map(|s| s.t).unwrap_or(0.0);
    let mut peaks: Vec<(f64, f32, bool)> = pick_peaks(samples)
        .into_iter()
        .map(|(t, z)| (t, z, false))
        .collect();
    for m in markers {
        peaks.push((*m, MARKER_PEAK_Z, true));
    }
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut windows: Vec<(f64, f32, bool)> = Vec::new();
    for (t, z, is_marker) in peaks {
        if windows
            .iter()
            .any(|(w, _, _)| (w - t).abs() < opts.min_separation_secs)
        {
            continue;
        }
        windows.push((t, z, is_marker));
    }
    let mut out: Vec<Candidate> = windows
        .iter()
        .map(|(t, z, is_marker)| {
            let start = (t - opts.context_secs).max(0.0);
            let end = if duration > 0.0 {
                (t + opts.context_secs).min(duration)
            } else {
                t + opts.context_secs
            };
            let dyn_norm = if *is_marker {
                0.0
            } else {
                (z / 3.0).clamp(0.0, 1.0)
            };
            let speech = (cue_density(cues, start, end) + exclaim_boost(cues, start, end)).min(1.0);
            let marker = if markers.iter().any(|m| *m >= start && *m <= end) {
                1.0
            } else {
                0.0
            };
            let score = W_DYN * dyn_norm + W_SPEECH * speech + W_MARKER * marker;
            let mut sources = Vec::new();
            if dyn_norm > 0.15 {
                sources.push("dynamics");
            }
            if speech > 0.05 {
                sources.push("speech");
            }
            if marker > 0.0 {
                sources.push("marker");
            }
            Candidate {
                start,
                end,
                score,
                sources,
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(opts.top_n.max(1));
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn samples() -> Vec<DynSample> {
        (0..100)
            .map(|i| {
                let t = i as f64;
                let d = if (40..50).contains(&i) { 0.9 } else { 0.05 };
                DynSample { t, d }
            })
            .collect()
    }
    #[test]
    fn empty_inputs_give_no_candidates() {
        assert!(build_candidates(&[], &[], &[], &Options::default()).is_empty());
    }
    #[test]
    fn peak_produces_window_clamped_to_duration() {
        let c = build_candidates(&samples(), &[], &[], &Options::default());
        assert_eq!(c.len(), 1);
        assert!(c[0].start <= 40.0);
        assert!(c[0].end >= 50.0);
        assert!(c[0].end <= 99.0);
        assert!(c[0].sources.contains(&"dynamics"));
    }
    #[test]
    fn close_peaks_merge_by_min_separation() {
        let mut s = samples();
        for x in s.iter_mut().take(70).skip(60) {
            x.d = 0.85;
        }
        let c = build_candidates(&s, &[], &[], &Options::default());
        assert_eq!(c.len(), 1);
    }
    #[test]
    fn marker_creates_candidate_without_dynamics() {
        let flat: Vec<DynSample> = (0..200)
            .map(|i| DynSample {
                t: i as f64,
                d: 0.05,
            })
            .collect();
        let c = build_candidates(&flat, &[], &[150.0], &Options::default());
        assert_eq!(c.len(), 1);
        assert!(c[0].sources.contains(&"marker"));
        assert!(!c[0].sources.contains(&"dynamics"));
        assert_eq!(c[0].start, 138.0);
    }
    #[test]
    fn cues_boost_score_and_sources() {
        let cues = vec![Cue {
            start: 35.0,
            end: 55.0,
            text: "wow!".into(),
        }];
        let plain = build_candidates(&samples(), &[], &[], &Options::default());
        let boosted = build_candidates(&samples(), &cues, &[], &Options::default());
        assert!(boosted[0].score > plain[0].score);
        assert!(boosted[0].sources.contains(&"speech"));
    }
    #[test]
    fn top_n_truncates_by_score() {
        let mut s = samples();
        for i in (10..20).chain(70..80) {
            s[i].d = 0.8;
        }
        let opts = Options {
            top_n: 2,
            min_separation_secs: 30.0,
            ..Options::default()
        };
        let c = build_candidates(&s, &[], &[], &opts);
        assert!(c.len() <= 2);
    }
    #[test]
    fn cue_density_clamps_overlap() {
        let cues = vec![
            Cue {
                start: 0.0,
                end: 10.0,
                text: "a".into(),
            },
            Cue {
                start: 10.0,
                end: 20.0,
                text: "b".into(),
            },
        ];
        assert_eq!(cue_density(&cues, 0.0, 20.0), 1.0);
        assert_eq!(cue_density(&cues, 5.0, 15.0), 1.0);
    }
}
