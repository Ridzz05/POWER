//! WAV files: a recording to listen to, and what whisper.cpp is sent.

use std::path::Path;

use super::RATE;

pub fn read(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut at, mut rate, mut channels) = (12, 0, 0);
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        match &bytes[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                if body[0] != 1 || body[14] != 16 {
                    return Err("only 16-bit PCM WAV is supported".into());
                }
                channels = body[2] as usize;
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            }
            b"data" if channels > 0 => {
                let samples: Vec<f32> = body.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
                let mono = samples.chunks(channels).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
                return Ok((mono, rate));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    Err("the WAV file has no audio".into())
}

pub fn encode(samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]); // PCM, mono
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}
