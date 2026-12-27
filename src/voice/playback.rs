//! Plays sound on the default speaker while it is still being made.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};

use crate::{log, phone, widget};

/// What the loudest sample is raised to, and by how much at the very most.
const LOUD: f32 = 0.8;
const MOST_GAIN: f32 = 5.0;

pub type SharedClip = Mutex<Clip>;

/// Audio on its way to the speaker, played while it is still being made.
#[derive(Default)]
pub struct Clip {
    bytes: Vec<u8>, // half a sample left over
    peak: f32,      // the loudest sample so far
    pub samples: VecDeque<f32>,
    pub failed: Option<String>,
    pub started: bool,
    pub done: bool,
}

impl Clip {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        let whole = self.bytes.len() & !1;
        let new: Vec<f32> =
            self.bytes.drain(..whole).collect::<Vec<_>>().chunks(2).map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.0).collect();
        // Some voices are recorded very quietly: turn those up, never past full scale.
        self.peak = new.iter().fold(self.peak, |most, s| most.max(s.abs()));
        let gain = (LOUD / self.peak).clamp(1.0, MOST_GAIN);
        self.started |= !new.is_empty();
        self.samples.extend(new.into_iter().map(|s| s * gain));
    }
}

/// Plays what `fill` puts in the clip. True when cut off. An error means nothing was heard.
pub fn play(stop: &mut impl FnMut() -> bool, rate: f64, fill: impl FnOnce(Arc<SharedClip>) + Send + 'static) -> Result<bool, String> {
    let asked = Instant::now();
    let clip = Arc::new(Mutex::new(Clip::default()));
    let filled = clip.clone();
    thread::spawn(move || fill(filled));
    if phone::speaker() {
        return on_phone(stop, rate, &clip, asked);
    }
    let _speaker = speaker(clip.clone(), rate)?; // opening it takes a moment, so the speech is begun first
    let mut waiting = true;
    loop {
        thread::sleep(Duration::from_millis(100));
        {
            let clip = clip.lock().unwrap();
            if waiting && clip.started {
                waiting = false;
                widget::sounding();
                log!("voice: first sound within {:.1} s", asked.elapsed().as_secs_f32());
            }
            if clip.done && clip.samples.is_empty() {
                if let (false, Some(e)) = (clip.started, &clip.failed) {
                    return Err(e.clone());
                }
                break;
            }
        }
        // Not under the lock: `stop` transcribes, and the audio must keep playing.
        if stop() {
            return Ok(true);
        }
    }
    thread::sleep(Duration::from_millis(300)); // the sound card's buffer and the room's echo
    Ok(false)
}

/// The phone as the speaker: the clip is sent at the pace it plays, so captions and "stop" keep working.
fn on_phone(stop: &mut impl FnMut() -> bool, rate: f64, clip: &SharedClip, asked: Instant) -> Result<bool, String> {
    // Sent this far ahead of what is playing, so that a hiccup of the network or the PC leaves no gap.
    const AHEAD: Duration = Duration::from_millis(1500);
    // The network and the phone's buffer: without it the end of the reply is heard as the owner.
    const TRAIL: Duration = Duration::from_millis(700);
    let mut taken = 0usize;
    let mut ends = Instant::now(); // when the phone will have played all it was sent
    loop {
        {
            let mut clip = clip.lock().unwrap();
            let now = Instant::now();
            let room = (now + AHEAD).saturating_duration_since(ends.max(now));
            let count = ((room.as_secs_f64() * rate) as usize).min(clip.samples.len());
            if count > 0 {
                let chunk: Vec<f32> = clip.samples.drain(..count).collect();
                if taken == 0 {
                    log!("voice: first sound sent to the phone after {:.1} s", asked.elapsed().as_secs_f32());
                }
                widget::sounding();
                phone::voice(&chunk, rate as u32);
                widget::sound(&chunk);
                taken += count;
                ends = ends.max(now) + Duration::from_secs_f64(count as f64 / rate);
            }
            let played = taken as f64 / rate - ends.saturating_duration_since(now).as_secs_f64();
            widget::progress(played.max(0.0) as f32, clip.done.then(|| ((taken + clip.samples.len()) as f64 / rate) as f32));
            if clip.done && clip.samples.is_empty() && now >= ends + TRAIL {
                return match &clip.failed {
                    Some(e) if !clip.started => Err(e.clone()),
                    _ => Ok(false),
                };
            }
        }
        thread::sleep(Duration::from_millis(100));
        if stop() {
            phone::flush();
            return Ok(true);
        }
    }
}

/// Plays the clip on the default speaker until dropped.
fn speaker(clip: Arc<Mutex<Clip>>, rate: f64) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no speaker found")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    match config.sample_format() {
        SampleFormat::F32 => output::<f32>(&device, config.into(), clip, rate),
        SampleFormat::I16 => output::<i16>(&device, config.into(), clip, rate),
        SampleFormat::I32 => output::<i32>(&device, config.into(), clip, rate),
        other => Err(format!("unsupported speaker format {other}")),
    }
}

fn output<T>(device: &cpal::Device, config: cpal::StreamConfig, clip: Arc<Mutex<Clip>>, rate: f64) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let step = rate / config.sample_rate as f64;
    let (mut from, mut to, mut at) = (0.0f32, 0.0f32, 1.0f64);
    let mut played = Vec::new();
    let mut taken = 0usize;
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &_| {
                let mut clip = clip.lock().unwrap();
                for frame in data.chunks_mut(channels) {
                    while at >= 1.0 {
                        let Some(next) = clip.samples.pop_front() else { break };
                        (from, to, at) = (to, next, at - 1.0);
                        taken += 1;
                    }
                    let mut sample = 0.0;
                    if at < 1.0 {
                        sample = from + (to - from) * at as f32;
                        at += step;
                    }
                    frame.fill(T::from_sample(sample));
                    played.push(sample);
                }
                widget::sound(&played);
                // For the captions to keep step with.
                widget::progress((taken as f64 / rate) as f32, clip.done.then(|| ((taken + clip.samples.len()) as f64 / rate) as f32));
                played.clear();
            },
            |e| {
                let e = e.to_string();
                if !e.contains("underrun") {
                    eprintln!("speaker: {e}");
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::Clip;

    #[test]
    fn samples_split_across_reads() {
        let mut clip = Clip::default();
        clip.feed(&[0x00]);
        assert!(!clip.started);
        clip.feed(&[0x40, 0x00]);
        clip.feed(&[0xc0]);
        assert_eq!(clip.samples, [0.8, -0.8]);
    }

    #[test]
    fn a_quiet_voice_is_turned_up_but_not_without_end() {
        let mut clip = Clip::default();
        clip.feed(&328i16.to_le_bytes()); // 0.01 of full scale
        assert!((clip.samples[0] - 0.05).abs() < 0.001);
        clip.feed(&i16::MAX.to_le_bytes());
        assert!(clip.samples[1] <= 1.0);
    }
}
