use crate::SttError;
use std::fs;
use std::path::Path;

const EXPECTED_RATE: u32 = 16000;

pub const RATE: u32 = EXPECTED_RATE;

pub fn write_pcm16_mono_16k(path: &Path, samples: &[f32]) -> Result<(), SttError> {
    let mut data: Vec<u8> = Vec::with_capacity(44 + samples.len() * 2);
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + samples.len() as u32 * 2).to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&EXPECTED_RATE.to_le_bytes());
    data.extend_from_slice(&(EXPECTED_RATE * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&(samples.len() as u32 * 2).to_le_bytes());
    for s in samples {
        data.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    fs::write(path, data)?;
    Ok(())
}

pub fn pcm16_mono_16k(path: &Path) -> Result<Vec<f32>, SttError> {
    let data = fs::read(path)?;
    parse_wav(&data)
}

fn parse_wav(data: &[u8]) -> Result<Vec<f32>, SttError> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(SttError::Wav("not a RIFF/WAVE file".into()));
    }
    let mut pos = 12usize;
    let mut channels: u16 = 0;
    let mut rate: u32 = 0;
    let mut bits: u16 = 0;
    let mut samples: Vec<f32> = Vec::new();
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body_start = pos + 8;
        let body_end = (body_start + size).min(data.len());
        match id {
            b"fmt " => {
                if size < 16 {
                    return Err(SttError::Wav("bad fmt chunk".into()));
                }
                channels =
                    u16::from_le_bytes(data[body_start + 2..body_start + 4].try_into().unwrap());
                rate = u32::from_le_bytes(data[body_start + 4..body_start + 8].try_into().unwrap());
                bits =
                    u16::from_le_bytes(data[body_start + 14..body_start + 16].try_into().unwrap());
            }
            b"data" => {
                let body = &data[body_start..body_end];
                for frame in body.chunks_exact(2) {
                    samples.push(i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0);
                }
            }
            _ => {}
        }
        pos = body_start + size + (size & 1);
    }
    if channels != 1 || rate != EXPECTED_RATE || bits != 16 {
        return Err(SttError::Wav(format!(
            "expected 16-bit mono {EXPECTED_RATE} Hz, got {bits}-bit {channels}ch {rate} Hz"
        )));
    }
    if samples.is_empty() {
        return Err(SttError::Wav("no audio data".into()));
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_wav(samples: &[i16]) -> Vec<u8> {
        let mut out = Vec::new();
        let data_len = (samples.len() * 2) as u32;
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&16000u32.to_le_bytes());
        out.extend_from_slice(&(16000u32 * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn parse_wav_ok() {
        let data = synth_wav(&[0, 16384, -32768, 32767]);
        let samples = parse_wav(&data).unwrap();
        assert_eq!(samples.len(), 4);
        assert_eq!(samples[0], 0.0);
        assert!((samples[1] - 0.5).abs() < 1e-4);
        assert!((samples[2] + 1.0).abs() < 1e-4);
        assert!((samples[3] - (32767.0 / 32768.0)).abs() < 1e-4);
    }

    #[test]
    fn parse_wav_rejects_wrong_format() {
        assert!(parse_wav(b"not a wav").is_err());
        let mut stereo = synth_wav(&[0; 8]);
        stereo[22] = 2;
        assert!(parse_wav(&stereo).is_err());
    }
}
