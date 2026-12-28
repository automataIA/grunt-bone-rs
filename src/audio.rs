use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use tracing::{debug, info, warn};

use crate::stt::SAMPLE_RATE;

const CLIPPING_THRESHOLD: f32 = 0.999;
// PulseAudio-compatible sources on PipeWire can emit a short invalid transient
// while the stream moves to its running state. Do not expose that startup data
// to the recorder or to the signal-quality diagnostics.
const INPUT_WARMUP: Duration = Duration::from_millis(300);
const INPUT_WARMUP_TIMEOUT: Duration = Duration::from_secs(2);

// How long to keep the input stream alive after a stop, waiting for the audio
// that is already captured but still in flight.
const DRAIN_POLL: Duration = Duration::from_millis(5);
const DRAIN_TIMEOUT: Duration = Duration::from_millis(250);

fn input_warmup_samples(sample_rate: u32, channels: u16) -> usize {
    (sample_rate as usize * usize::from(channels)).saturating_mul(INPUT_WARMUP.as_millis() as usize)
        / 1_000
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AudioStats {
    pub sample_count: usize,
    pub non_finite_samples: usize,
    pub clipped_samples: usize,
    pub peak: f32,
    pub rms: f32,
    pub dc_offset: f32,
}

impl AudioStats {
    pub fn clipped_ratio(self) -> f32 {
        if self.sample_count == 0 {
            0.0
        } else {
            self.clipped_samples as f32 / self.sample_count as f32
        }
    }
}

pub fn audio_stats(samples: &[f32]) -> AudioStats {
    audio_stats_from_iter(samples.iter().copied())
}

fn audio_stats_from_iter(samples: impl Iterator<Item = f32>) -> AudioStats {
    let mut stats = AudioStats::default();
    let mut sum = 0.0_f64;
    let mut sum_squares = 0.0_f64;
    let mut finite_samples = 0_usize;

    for sample in samples {
        stats.sample_count += 1;
        if !sample.is_finite() {
            stats.non_finite_samples += 1;
            continue;
        }
        finite_samples += 1;
        let sample = sample as f64;
        let amplitude = sample.abs();
        stats.peak = stats.peak.max(amplitude as f32);
        stats.clipped_samples += usize::from(amplitude >= CLIPPING_THRESHOLD as f64);
        sum += sample;
        sum_squares += sample * sample;
    }

    if finite_samples > 0 {
        stats.dc_offset = (sum / finite_samples as f64) as f32;
        stats.rms = (sum_squares / finite_samples as f64).sqrt() as f32;
    }
    stats
}

/// Compute independent statistics for each interleaved input channel.
pub fn channel_audio_stats(samples: &[f32], channels: u16) -> Vec<AudioStats> {
    let channels = usize::from(channels.max(1));
    (0..channels)
        .map(|channel| {
            audio_stats_from_iter(samples.iter().skip(channel).step_by(channels).copied())
        })
        .collect()
}

fn log_audio_stats(label: &str, channel: Option<usize>, stats: AudioStats) {
    let clipped_pct = stats.clipped_ratio() * 100.0;
    if stats.clipped_samples > 0 || stats.non_finite_samples > 0 {
        warn!(
            label,
            channel,
            samples = stats.sample_count,
            peak = stats.peak,
            rms = stats.rms,
            dc_offset = stats.dc_offset,
            clipped_samples = stats.clipped_samples,
            clipped_pct,
            non_finite_samples = stats.non_finite_samples,
            "microphone input quality problem"
        );
    } else {
        info!(
            label,
            channel,
            samples = stats.sample_count,
            peak = stats.peak,
            rms = stats.rms,
            dc_offset = stats.dc_offset,
            "audio capture statistics"
        );
    }
}

/// Captures microphone audio at the device's native format.
///
/// Note: `cpal::Stream` is not `Send`; keep a `Recorder` on the thread
/// that created it.
pub struct Recorder {
    stream: cpal::Stream,
    buf: Arc<Mutex<Vec<f32>>>,
    level: Arc<AtomicU32>,
    received_samples: Arc<AtomicUsize>,
    started: Instant,
    device_name: String,
    sample_rate: u32,
    channels: u16,
}

/// Mono samples captured at the microphone's native sample rate.
pub struct NativeAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

fn store_level(level: &AtomicU32, chunk: &[f32]) {
    if chunk.is_empty() {
        return;
    }
    let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt();
    level.store(rms.to_bits(), Ordering::Relaxed);
}

impl Recorder {
    /// Open the configured input device (or the system default) and start capturing.
    pub fn start(input_device: &str) -> Result<Self> {
        let host = preferred_input_host();
        Self::start_on_host(&host, input_device, false)
    }

    #[cfg(target_os = "linux")]
    pub fn start_low_latency(input_device: &str) -> Result<Self> {
        let host = preferred_input_host();
        if host.id() == cpal::HostId::PulseAudio {
            match Self::start_on_host(&host, input_device, true) {
                Ok(recorder) => return Ok(recorder),
                Err(e) => {
                    warn!("low-latency input failed, retrying with the default buffer: {e:#}")
                }
            }
        }
        Self::start_on_host(&host, input_device, false)
    }

    fn start_on_host(host: &cpal::Host, input_device: &str, low_latency: bool) -> Result<Self> {
        let device = select_input_device(host, input_device)?;
        let config = device
            .default_input_config()
            .context("no default input config for device")?;

        #[cfg(target_os = "linux")]
        let config = {
            if config.sample_format() == cpal::SampleFormat::F32
                && let Ok(mut supported) = device.supported_input_configs()
                && let Some(c) = supported.find(|c| c.sample_format() == cpal::SampleFormat::I16)
            {
                let target_rate = config.sample_rate();
                let min = c.min_sample_rate();
                let max = c.max_sample_rate();
                let rate = if target_rate >= min && target_rate <= max {
                    target_rate
                } else {
                    max
                };
                c.with_sample_rate(rate)
            } else {
                config
            }
        };
        let device_name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "?".into());
        info!(
            device = device_name,
            rate = config.sample_rate(),
            channels = config.channels(),
            format = ?config.sample_format(),
            "recording started"
        );

        let sample_rate = config.sample_rate();
        let channels = config.channels();
        let mut stream_config = config.config();
        if low_latency {
            // CPAL uses this frame count to request a 20 ms PulseAudio fragment.
            stream_config.buffer_size = cpal::BufferSize::Fixed(sample_rate / 50);
        }
        let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
        let level = Arc::new(AtomicU32::new(0));
        let received_samples = Arc::new(AtomicUsize::new(0));
        let awaiting_first_sample = Arc::new(AtomicBool::new(false));
        let count_samples = {
            let received_samples = Arc::clone(&received_samples);
            let awaiting_first_sample = Arc::clone(&awaiting_first_sample);
            move |count: usize| {
                if count != 0 && awaiting_first_sample.load(Ordering::Relaxed) {
                    awaiting_first_sample.store(false, Ordering::Relaxed);
                    debug!("first retained audio sample");
                }
                received_samples.fetch_add(count, Ordering::Release);
            }
        };
        let err_fn = |e| warn!("audio stream error: {e}");

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let buf = Arc::clone(&buf);
                let level = Arc::clone(&level);
                device.build_input_stream(
                    stream_config,
                    move |data: &[f32], _: &_| {
                        store_level(&level, data);
                        let mut locked = buf.lock().unwrap();
                        locked.extend_from_slice(data);
                        count_samples(data.len());
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::I16 => {
                let buf = Arc::clone(&buf);
                let level = Arc::clone(&level);
                device.build_input_stream(
                    stream_config,
                    move |data: &[i16], _: &_| {
                        let mut locked = buf.lock().unwrap();
                        let start = locked.len();
                        locked.extend(data.iter().map(|&s| s as f32 / i16::MAX as f32));
                        store_level(&level, &locked[start..]);
                        count_samples(data.len());
                    },
                    err_fn,
                    None,
                )?
            }
            cpal::SampleFormat::I32 => {
                let buf = Arc::clone(&buf);
                let level = Arc::clone(&level);
                device.build_input_stream(
                    stream_config,
                    move |data: &[i32], _: &_| {
                        let mut locked = buf.lock().unwrap();
                        let start = locked.len();
                        locked.extend(data.iter().map(|&s| s as f32 / i32::MAX as f32));
                        store_level(&level, &locked[start..]);
                        count_samples(data.len());
                    },
                    err_fn,
                    None,
                )?
            }
            other => anyhow::bail!("unsupported input sample format: {other:?}"),
        };
        stream.play().context("failed to start audio stream")?;

        let warmup_samples = input_warmup_samples(sample_rate, channels);
        let deadline = Instant::now() + INPUT_WARMUP_TIMEOUT;
        while received_samples.load(Ordering::Acquire) < warmup_samples && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        anyhow::ensure!(
            received_samples.load(Ordering::Acquire) >= warmup_samples,
            "microphone produced no audio during stream warm-up"
        );
        let started = {
            let mut locked = buf.lock().unwrap();
            locked.clear();
            received_samples.store(0, Ordering::Release);
            level.store(0.0_f32.to_bits(), Ordering::Relaxed);
            awaiting_first_sample
                .store(tracing::enabled!(tracing::Level::DEBUG), Ordering::Relaxed);
            Instant::now()
        };
        info!(
            discarded_ms = INPUT_WARMUP.as_millis(),
            "input stream ready"
        );

        Ok(Self {
            stream,
            buf,
            level,
            received_samples,
            started,
            device_name,
            sample_rate,
            channels,
        })
    }

    /// Name reported by CPAL for the input device that was actually opened.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Latest microphone RMS level in [0.0, ~1.0], updated per audio chunk.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    /// Sample rate selected by the input device.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The audio captured so far as 16 kHz mono f32 samples, without
    /// stopping the stream. Feeds incremental (live) transcription.
    pub fn snapshot(&self) -> Result<Vec<f32>> {
        let raw = self.buf.lock().unwrap().clone();
        let mono = downmix_mono(&raw, self.channels);
        resample_to_16k(&mono, self.sample_rate)
    }

    /// Stop capturing and return the recording as 16 kHz mono f32 samples.
    pub fn stop(self) -> Result<Vec<f32>> {
        let native = self.stop_native_mono();
        resample_to_16k(&native.samples, native.sample_rate)
    }

    /// Wait for the audio the device has already captured but not yet handed
    /// to the callback.
    ///
    /// Dropping the stream throws that away: measured on the dev host, a 3 s
    /// capture came back 98.7 ms short, every time — the last word of a
    /// dictation.
    ///
    /// The target is wall-clock, not "the callback went quiet": PulseAudio
    /// delivers in bursts every 70-100 ms, so a quiet gap says nothing about
    /// what is still in flight. Wait until as many samples have arrived as the
    /// elapsed recording time implies, then stop — usually within one burst.
    fn drain(&self) {
        let elapsed = self.started.elapsed();
        let expected = (elapsed.as_secs_f64()
            * f64::from(self.sample_rate)
            * f64::from(self.channels)) as usize;
        let deadline = Instant::now() + DRAIN_TIMEOUT;
        while self.received_samples.load(Ordering::Acquire) < expected {
            if Instant::now() >= deadline {
                debug!(
                    missing = expected - self.received_samples.load(Ordering::Acquire),
                    "input stream did not deliver its tail in time"
                );
                return;
            }
            std::thread::sleep(DRAIN_POLL);
        }
    }

    /// Stop capturing and return mono audio without resampling it.
    ///
    /// This is intended for reproducible benchmark captures. Normal STT callers
    /// should use [`Self::stop`] so the model continues to receive 16 kHz audio.
    pub fn stop_native_mono(self) -> NativeAudio {
        self.drain();
        drop(self.stream);
        let raw = std::mem::take(&mut *self.buf.lock().unwrap());
        for (channel, stats) in channel_audio_stats(&raw, self.channels)
            .into_iter()
            .enumerate()
        {
            log_audio_stats("input", Some(channel), stats);
        }
        let mono = downmix_mono(&raw, self.channels);
        log_audio_stats("downmixed", None, audio_stats(&mono));
        NativeAudio {
            samples: mono,
            sample_rate: self.sample_rate,
        }
    }
}

fn preferred_input_host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
        return host;
    }
    cpal::default_host()
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device
        .description()
        .ok()
        .map(|description| description.name().to_string())
}

fn select_input_device(host: &cpal::Host, requested: &str) -> Result<cpal::Device> {
    let requested = requested.trim();
    if !requested.is_empty() {
        match host.input_devices() {
            Ok(devices) => {
                for device in devices {
                    if device_name(&device).as_deref() == Some(requested) {
                        info!(device = requested, "using configured input device");
                        return Ok(device);
                    }
                }
                warn!(
                    device = requested,
                    "configured input device is unavailable; using system default"
                );
            }
            Err(error) => warn!(
                device = requested,
                %error,
                "cannot enumerate input devices; using system default"
            ),
        }
    }
    host.default_input_device()
        .context("no default input device (microphone) found")
}

/// Input-device names exposed by the same host used for recording.
#[cfg(feature = "ui")]
pub fn input_device_names() -> Result<Vec<String>> {
    let host = preferred_input_host();
    let mut names: Vec<String> = host
        .input_devices()
        .context("cannot enumerate input devices")?
        .filter_map(|device| device_name(&device))
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Trim leading/trailing silence using a per-frame RMS gate, keeping a
/// safety margin around detected speech. Returns the original slice's
/// speech window as a new Vec.
pub fn trim_silence(samples: &[f32]) -> Vec<f32> {
    const FRAME: usize = 320; // 20 ms at 16 kHz
    const MARGIN_FRAMES: usize = 15; // 300 ms kept on each side
    const RMS_THRESHOLD: f32 = 0.003;

    let rms_of =
        |frame: &[f32]| (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
    let frames: Vec<bool> = samples
        .chunks(FRAME)
        .map(|f| rms_of(f) > RMS_THRESHOLD)
        .collect();

    let Some(first) = frames.iter().position(|&v| v) else {
        return samples.to_vec(); // no speech detected: leave untouched
    };
    let last = frames.iter().rposition(|&v| v).unwrap_or(first);

    let start = first.saturating_sub(MARGIN_FRAMES) * FRAME;
    let end = ((last + 1 + MARGIN_FRAMES) * FRAME).min(samples.len());
    samples[start..end].to_vec()
}

/// Average interleaved channels down to mono.
pub fn downmix_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    let ch = channels as usize;
    samples
        .chunks_exact(ch)
        .map(|frame| frame.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// Resample mono audio from `from_rate` to the model's 16 kHz.
pub fn resample_to_16k(samples: &[f32], from_rate: u32) -> Result<Vec<f32>> {
    if from_rate == SAMPLE_RATE || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    let mut resampler = Fft::<f32>::new(
        from_rate as usize,
        SAMPLE_RATE as usize,
        1024,
        1,
        FixedSync::Input,
    )
    .context("failed to create resampler")?;
    let input = InterleavedSlice::new(samples, 1, samples.len())
        .context("failed to wrap samples for resampling")?;
    let output = resampler
        .process_all(&input, samples.len(), None)
        .context("resampling failed")?;
    Ok(output.take_data())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmup_sample_count_includes_every_channel() {
        assert_eq!(input_warmup_samples(48_000, 2), 28_800);
        assert_eq!(input_warmup_samples(16_000, 1), 4_800);
    }

    #[test]
    fn downmix_averages_channels() {
        let stereo = [1.0, 0.0, 0.5, 0.5, -1.0, 1.0];
        assert_eq!(downmix_mono(&stereo, 2), vec![0.5, 0.5, 0.0]);
    }

    #[test]
    fn downmix_mono_is_identity() {
        let mono = [0.1, 0.2, 0.3];
        assert_eq!(downmix_mono(&mono, 1), mono.to_vec());
    }

    #[test]
    fn resample_48k_to_16k_length_and_tone() {
        // 1 s of a 440 Hz sine at 48 kHz.
        let n = 48_000;
        let sine: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let out = resample_to_16k(&sine, 48_000).unwrap();
        // Expect ~16000 samples (allow small resampler edge trimming).
        assert!(
            (out.len() as i64 - 16_000).abs() < 200,
            "unexpected length {}",
            out.len()
        );
        // The tone must survive: count zero crossings ≈ 2 * 440.
        let crossings = out.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
        assert!(
            (crossings as i64 - 880).abs() < 40,
            "zero crossings {crossings}, expected ~880"
        );
    }

    #[test]
    fn resample_same_rate_is_identity() {
        let data = [0.1_f32, -0.2, 0.3];
        assert_eq!(resample_to_16k(&data, 16_000).unwrap(), data.to_vec());
    }

    #[test]
    fn trim_silence_keeps_configured_margins() {
        const FRAME: usize = 320;
        let mut samples = vec![0.0; 50 * FRAME];
        samples[20 * FRAME..22 * FRAME].fill(0.01);

        let trimmed = trim_silence(&samples);

        // Speech occupies frames 20-21; the 15-frame margin retains 5-36.
        assert_eq!(trimmed.len(), 32 * FRAME);
        assert!(trimmed[..15 * FRAME].iter().all(|&sample| sample == 0.0));
        assert!(
            trimmed[15 * FRAME..17 * FRAME]
                .iter()
                .all(|&sample| sample == 0.01)
        );
        assert!(trimmed[17 * FRAME..].iter().all(|&sample| sample == 0.0));
    }

    #[test]
    fn trim_silence_leaves_all_silence_untouched() {
        let samples = vec![0.0; 1_000];
        assert_eq!(trim_silence(&samples), samples);
    }

    #[test]
    fn trim_silence_accepts_empty_input() {
        assert!(trim_silence(&[]).is_empty());
    }

    #[test]
    fn audio_stats_reports_level_dc_and_clipping() {
        let stats = audio_stats(&[-1.0, -0.5, 0.5, 1.0]);
        assert_eq!(stats.sample_count, 4);
        assert_eq!(stats.non_finite_samples, 0);
        assert_eq!(stats.clipped_samples, 2);
        assert_eq!(stats.peak, 1.0);
        assert_eq!(stats.dc_offset, 0.0);
        assert!((stats.rms - (0.625_f32).sqrt()).abs() < 1e-6);
        assert_eq!(stats.clipped_ratio(), 0.5);
    }

    #[test]
    fn audio_stats_ignores_non_finite_values_in_levels() {
        let stats = audio_stats(&[f32::NAN, f32::INFINITY, -0.25, 0.25]);
        assert_eq!(stats.sample_count, 4);
        assert_eq!(stats.non_finite_samples, 2);
        assert_eq!(stats.clipped_samples, 0);
        assert_eq!(stats.peak, 0.25);
        assert_eq!(stats.rms, 0.25);
        assert_eq!(stats.dc_offset, 0.0);
    }

    #[test]
    fn channel_stats_keep_interleaved_channels_separate() {
        let stats = channel_audio_stats(&[1.0, 0.25, -1.0, -0.25], 2);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].clipped_samples, 2);
        assert_eq!(stats[0].rms, 1.0);
        assert_eq!(stats[1].clipped_samples, 0);
        assert_eq!(stats[1].rms, 0.25);
    }

    #[test]
    fn empty_audio_stats_have_zero_ratio() {
        assert_eq!(audio_stats(&[]).clipped_ratio(), 0.0);
    }
}
