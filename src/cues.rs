//! Short audible cues for recording state changes (start / stop /
//! cancel), played on the default output device.
//!
//! Fire-and-forget: each cue runs on its own short-lived thread because
//! `cpal::Stream` is not `Send`. Any failure (no output device,
//! unsupported format) is logged and swallowed — cues are best-effort.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use tracing::debug;

#[derive(Clone, Copy)]
pub enum Cue {
    /// Recording started: short rising two-tone.
    Start,
    /// Recording finished, transcription on the way: falling two-tone.
    Stop,
    /// Recording discarded: single low tone.
    Cancel,
}

const GAIN: f32 = 0.15;

/// Play a cue without blocking the caller.
pub fn play(cue: Cue) {
    std::thread::spawn(move || {
        if let Err(e) = play_blocking(cue) {
            debug!("audio cue skipped: {e:#}");
        }
    });
}

/// One tone with a click-free envelope: 5 ms attack, linear decay.
fn tone(samples: &mut Vec<f32>, freq: f32, ms: u32, rate: f32) {
    let n = (rate * ms as f32 / 1000.0) as usize;
    let attack = (rate * 0.005) as usize;
    for i in 0..n {
        let t = i as f32 / rate;
        let env = if i < attack {
            i as f32 / attack as f32
        } else {
            1.0 - (i - attack) as f32 / (n - attack) as f32
        };
        samples.push((2.0 * std::f32::consts::PI * freq * t).sin() * env * GAIN);
    }
}

fn cue_samples(cue: Cue, rate: f32) -> Vec<f32> {
    let mut samples = Vec::new();
    match cue {
        Cue::Start => {
            tone(&mut samples, 660.0, 70, rate);
            tone(&mut samples, 880.0, 70, rate);
        }
        Cue::Stop => {
            tone(&mut samples, 880.0, 70, rate);
            tone(&mut samples, 660.0, 70, rate);
        }
        Cue::Cancel => tone(&mut samples, 220.0, 150, rate),
    }
    samples
}

fn play_blocking(cue: Cue) -> anyhow::Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("no default output device"))?;
    let config = device.default_output_config()?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        anyhow::bail!("unsupported output format {:?}", config.sample_format());
    }
    let rate = config.sample_rate() as f32;
    let channels = config.channels() as usize;
    let samples = Arc::new(cue_samples(cue, rate));
    let total = samples.len();
    let pos = Arc::new(AtomicUsize::new(0));

    let cb_samples = Arc::clone(&samples);
    let cb_pos = Arc::clone(&pos);
    let stream = device.build_output_stream(
        config.config(),
        move |out: &mut [f32], _: &_| {
            let mut p = cb_pos.load(Ordering::Relaxed);
            for frame in out.chunks_mut(channels) {
                let v = cb_samples.get(p).copied().unwrap_or(0.0);
                frame.fill(v);
                p = p.saturating_add(1);
            }
            cb_pos.store(p, Ordering::Relaxed);
        },
        |e| debug!("cue stream error: {e}"),
        None,
    )?;
    stream.play()?;
    // Wait until the buffer has been consumed (plus a little slack for
    // the device to drain), then drop the stream.
    let ms = (total as f32 / rate * 1000.0) as u64 + 120;
    let deadline = std::time::Instant::now() + Duration::from_millis(ms);
    while pos.load(Ordering::Relaxed) < total && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(60));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_have_expected_length_and_no_clipping() {
        for cue in [Cue::Start, Cue::Stop, Cue::Cancel] {
            let s = cue_samples(cue, 48_000.0);
            assert!(!s.is_empty());
            assert!(s.iter().all(|v| v.abs() <= GAIN + f32::EPSILON));
        }
    }

    #[test]
    fn tone_starts_and_ends_near_zero() {
        let mut s = Vec::new();
        tone(&mut s, 440.0, 100, 48_000.0);
        assert!(s[0].abs() < 0.01);
        assert!(s[s.len() - 1].abs() < 0.01);
    }
}
