//! Форматирование и разбор таймкодов.
//!
//! Канонический формат отображения — `HH:MM:SS.mmm`. При разборе принимаются
//! `SS(.mmm)`, `MM:SS(.mmm)`, `HH:MM:SS(.mmm)` (см. docs/schema.md → «Время»).

/// Форматирует секунды в `HH:MM:SS.mmm`.
pub fn format_hms(seconds: f64) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Разбирает таймкод в секунды. Принимает `SS(.mmm)`, `MM:SS(.mmm)`, `HH:MM:SS(.mmm)`.
pub fn parse_hms(input: &str) -> Result<f64, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("пустой таймкод".into());
    }
    let mut parts: Vec<f64> = Vec::new();
    for part in input.split(':') {
        let part = part.trim();
        let v: f64 = part
            .parse()
            .map_err(|_| format!("не число в таймкоде: '{part}'"))?;
        if v < 0.0 {
            return Err(format!("отрицательная компонента: '{part}'"));
        }
        parts.push(v);
    }
    let seconds = match parts.len() {
        1 => parts[0],
        2 => parts[0] * 60.0 + parts[1],
        3 => parts[0] * 3600.0 + parts[1] * 60.0 + parts[2],
        n => return Err(format!("слишком много компонент: {n}")),
    };
    Ok(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_basic() {
        assert_eq!(format_hms(0.0), "00:00:00.000");
        assert_eq!(format_hms(123.456), "00:02:03.456");
        assert_eq!(format_hms(3723.5), "01:02:03.500");
    }

    #[test]
    fn parse_basic() {
        assert_eq!(parse_hms("123.456").unwrap(), 123.456);
        assert_eq!(parse_hms("2:03.5").unwrap(), 123.5);
        assert_eq!(parse_hms("1:02:03").unwrap(), 3723.0);
        assert_eq!(parse_hms(" 01:02:03.500 ").unwrap(), 3723.5);
    }

    #[test]
    fn parse_rejects_garbage() {
        assert!(parse_hms("").is_err());
        assert!(parse_hms("abc").is_err());
        assert!(parse_hms("1:2:3:4").is_err());
        assert!(parse_hms("-5").is_err());
    }

    #[test]
    fn roundtrip() {
        for t in [0.0, 0.001, 1.5, 59.999, 60.0, 3661.25] {
            let s = format_hms(t);
            assert_eq!(parse_hms(&s).unwrap(), t);
        }
    }
}
