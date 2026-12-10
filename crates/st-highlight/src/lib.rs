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
impl Options {
    pub fn for_duration(duration: f64) -> Self {
        let top_n = ((duration / 240.0).round() as usize).clamp(8, 40);
        Self {
            min_separation_secs: 45.0,
            top_n,
            ..Self::default()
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
struct Anchor {
    t: f64,
    start: f64,
    end: f64,
    dyn_norm: f32,
    apm_norm: f32,
    speech: f32,
    marker: f32,
    score: f32,
    priority: f32,
}
const W_DYN: f32 = 0.40;
const W_APM: f32 = 0.30;
const W_SPEECH: f32 = 0.20;
const W_MARKER: f32 = 0.10;
const PEAK_MIN_Z: f32 = 0.25;
const MARKER_PRIORITY: f32 = 1.0;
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
fn window_mean(samples: &[DynSample], ctx: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(samples.len());
    let mut lo = 0usize;
    for s in samples {
        let ta = s.t - ctx;
        let tb = s.t + ctx;
        while lo < samples.len() && samples[lo].t < ta {
            lo += 1;
        }
        let mut sum = 0.0;
        let mut wsum = 0.0;
        let mut j = lo;
        while j < samples.len() && samples[j].t <= tb {
            let w = 1.0 - ((samples[j].t - s.t).abs() / ctx).min(1.0);
            sum += samples[j].d as f64 * w;
            wsum += w;
            j += 1;
        }
        out.push(if wsum > 0.0 { sum / wsum } else { 0.0 });
    }
    out
}
fn zscores(values: &[f64]) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let sd = var.sqrt().max(1e-9);
    values.iter().map(|v| ((v - mean) / sd) as f32).collect()
}
fn pick_peaks(times: &[f64], z: &[f32]) -> Vec<(f64, f32)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < z.len() {
        let mut j = i;
        while j + 1 < z.len() && z[j + 1] == z[i] {
            j += 1;
        }
        let left = if i == 0 { f32::NEG_INFINITY } else { z[i - 1] };
        let right = if j + 1 == z.len() {
            f32::NEG_INFINITY
        } else {
            z[j + 1]
        };
        if z[i] >= PEAK_MIN_Z && z[i] > left && z[i] > right {
            out.push((times[(i + j) / 2], z[i]));
        }
        i = j + 1;
    }
    out
}
fn z_at(times: &[f64], z: &[f32], t: f64) -> f32 {
    if times.is_empty() {
        return 0.0;
    }
    let idx = times.partition_point(|x| *x < t);
    let lo = idx.saturating_sub(1);
    let hi = idx.min(times.len() - 1);
    if (times[lo] - t).abs() <= (times[hi] - t).abs() {
        z[lo]
    } else {
        z[hi]
    }
}
pub fn build_candidates(
    samples: &[DynSample],
    apm: &[DynSample],
    cues: &[Cue],
    markers: &[f64],
    opts: &Options,
) -> Vec<Candidate> {
    let duration = samples
        .iter()
        .chain(apm.iter())
        .map(|s| s.t)
        .fold(0.0, f64::max);
    let dyn_times: Vec<f64> = samples.iter().map(|s| s.t).collect();
    let apm_times: Vec<f64> = apm.iter().map(|s| s.t).collect();
    let dyn_z = zscores(&window_mean(samples, opts.context_secs));
    let apm_z = zscores(&window_mean(apm, opts.context_secs));
    let mut anchor_times: Vec<(f64, bool)> = Vec::new();
    for (t, _) in pick_peaks(&dyn_times, &dyn_z) {
        anchor_times.push((t, false));
    }
    for (t, _) in pick_peaks(&apm_times, &apm_z) {
        anchor_times.push((t, false));
    }
    for m in markers {
        anchor_times.push((*m, true));
    }
    let mut anchors: Vec<Anchor> = anchor_times
        .iter()
        .map(|(t, is_marker)| {
            let end = (t + opts.context_secs).min(duration.max(*t));
            let start = (t - opts.context_secs).max(0.0).min(end);
            let dyn_norm = (z_at(&dyn_times, &dyn_z, *t) / 3.0).clamp(0.0, 1.0);
            let apm_norm = (z_at(&apm_times, &apm_z, *t) / 3.0).clamp(0.0, 1.0);
            let speech = (cue_density(cues, start, end) + exclaim_boost(cues, start, end)).min(1.0);
            let marker = if markers.iter().any(|m| *m >= start && *m <= end) {
                1.0
            } else {
                0.0
            };
            let score = W_DYN * dyn_norm + W_APM * apm_norm + W_SPEECH * speech + W_MARKER * marker;
            let priority = if *is_marker {
                MARKER_PRIORITY + score
            } else {
                score
            };
            Anchor {
                t: *t,
                start,
                end,
                dyn_norm,
                apm_norm,
                speech,
                marker,
                score,
                priority,
            }
        })
        .collect();
    anchors.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    let mut picked: Vec<Anchor> = Vec::new();
    for a in anchors {
        if picked
            .iter()
            .any(|p| (p.t - a.t).abs() < opts.min_separation_secs)
        {
            continue;
        }
        picked.push(a);
        if picked.len() >= opts.top_n.max(1) {
            break;
        }
    }
    let mut out: Vec<Candidate> = picked
        .into_iter()
        .map(|a| {
            let mut sources = Vec::new();
            if a.dyn_norm > 0.15 {
                sources.push("dynamics");
            }
            if a.apm_norm > 0.15 {
                sources.push("apm");
            }
            if a.speech > 0.05 {
                sources.push("speech");
            }
            if a.marker > 0.0 {
                sources.push("marker");
            }
            Candidate {
                start: a.start,
                end: a.end,
                score: a.score,
                sources,
            }
        })
        .collect();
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
    fn apm_samples() -> Vec<DynSample> {
        (0..100)
            .map(|i| {
                let t = i as f64;
                let d = if (40..50).contains(&i) { 40.0 } else { 1.0 };
                DynSample { t, d }
            })
            .collect()
    }
    fn flat() -> Vec<DynSample> {
        (0..100)
            .map(|i| DynSample {
                t: i as f64,
                d: 0.05,
            })
            .collect()
    }
    #[test]
    fn empty_inputs_give_no_candidates() {
        assert!(build_candidates(&[], &[], &[], &[], &Options::default()).is_empty());
    }
    #[test]
    fn flat_inputs_give_no_candidates() {
        let f = flat();
        assert!(build_candidates(&f, &f, &[], &[], &Options::default()).is_empty());
    }
    #[test]
    fn peak_produces_window_clamped_to_duration() {
        let c = build_candidates(&samples(), &[], &[], &[], &Options::default());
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
        let c = build_candidates(&s, &[], &[], &[], &Options::default());
        assert_eq!(c.len(), 1);
    }
    #[test]
    fn marker_creates_candidate_without_dynamics() {
        let flat = flat();
        let c = build_candidates(&flat, &[], &[], &[150.0], &Options::default());
        assert_eq!(c.len(), 1);
        assert!(c[0].sources.contains(&"marker"));
        assert!(!c[0].sources.contains(&"dynamics"));
        assert_eq!(c[0].start, 138.0);
    }
    #[test]
    fn apm_channel_creates_candidate_without_dynamics() {
        let flat = flat();
        let c = build_candidates(&flat, &apm_samples(), &[], &[], &Options::default());
        assert_eq!(c.len(), 1);
        assert!(c[0].sources.contains(&"apm"));
        assert!(!c[0].sources.contains(&"dynamics"));
    }
    #[test]
    fn markers_outrank_signal_peaks() {
        let opts = Options {
            min_separation_secs: 20.0,
            ..Options::default()
        };
        let c = build_candidates(&samples(), &[], &[], &[90.0], &opts);
        assert_eq!(c.len(), 2);
        assert!(c[1].sources.contains(&"marker"));
    }
    #[test]
    fn cues_boost_score_and_sources() {
        let cues = vec![Cue {
            start: 35.0,
            end: 55.0,
            text: "wow!".into(),
        }];
        let plain = build_candidates(&samples(), &[], &[], &[], &Options::default());
        let boosted = build_candidates(&samples(), &[], &cues, &[], &Options::default());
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
        let c = build_candidates(&s, &[], &[], &[], &opts);
        assert!(c.len() <= 2);
    }
    #[test]
    fn for_duration_scales_top_n() {
        assert_eq!(Options::for_duration(600.0).top_n, 8);
        assert_eq!(Options::for_duration(7200.0).top_n, 30);
        assert_eq!(Options::for_duration(60000.0).top_n, 40);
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
