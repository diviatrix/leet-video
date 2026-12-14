use super::timeline::{TranscriptSegment, TIME_EPS};

#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleLine {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn subtitle_lines(
    segments: &[TranscriptSegment],
    in_point: f64,
    out_point: f64,
) -> Vec<SubtitleLine> {
    let duration = out_point - in_point;
    if duration <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for seg in segments {
        if seg.end <= in_point || seg.start >= out_point {
            continue;
        }
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let start = (seg.start - in_point).max(0.0);
        let end = (seg.end - in_point).min(duration);
        if end - start <= TIME_EPS {
            continue;
        }
        out.push(SubtitleLine {
            start,
            end,
            text: text.to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, text: &str) -> TranscriptSegment {
        TranscriptSegment {
            start,
            end,
            text: text.into(),
        }
    }

    fn assert_close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn lines_are_shifted_clamped_and_filtered() {
        let segs = vec![
            seg(0.5, 1.5, "before"),
            seg(120.2, 122.9, "  inside  "),
            seg(126.0, 140.0, "crossing out"),
            seg(130.0, 131.0, "   "),
        ];
        let lines = subtitle_lines(&segs, 120.0, 127.5);
        assert_eq!(lines.len(), 2);
        assert_close(lines[0].start, 0.2);
        assert_close(lines[0].end, 2.9);
        assert_eq!(lines[0].text, "inside");
        assert_close(lines[1].start, 6.0);
        assert_close(lines[1].end, 7.5);
        assert_eq!(lines[1].text, "crossing out");
    }

    #[test]
    fn empty_window_yields_nothing() {
        assert!(subtitle_lines(&[seg(0.0, 1.0, "x")], 5.0, 5.0).is_empty());
    }

    #[test]
    fn zero_length_clamp_is_skipped() {
        assert!(subtitle_lines(&[seg(3.0, 5.0, "x")], 0.0, 3.0).is_empty());
    }
}
