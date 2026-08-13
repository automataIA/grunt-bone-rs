//! Conservative offline reduction of stationary broadband microphone noise.
//!
//! The estimator learns a noise spectrum from the quietest frames in the
//! recording, so the application does not need a separate noise-profile step.

use std::borrow::Cow;

use anyhow::{Context, Result};
use realfft::RealFftPlanner;

const FFT_SIZE: usize = 512;
const HOP_SIZE: usize = 128;
const NOISE_FRAME_FRACTION: f32 = 0.20;
const MIN_NOISE_FRAMES: usize = 4;
const POWER_EPSILON: f32 = 1.0e-12;

/// Fixed product preset selected by the microphone listening tests.
pub const STT_REDUCTION_DB: f32 = 9.0;

/// Prepare microphone audio for STT without changing the original buffer.
///
/// The disabled path borrows the input directly, so the default transcription
/// path has neither altered samples nor an extra allocation.
pub fn prepare_for_stt(samples: &[f32], enabled: bool) -> Result<Cow<'_, [f32]>> {
    if enabled {
        reduce_stationary_noise(samples, STT_REDUCTION_DB).map(Cow::Owned)
    } else {
        Ok(Cow::Borrowed(samples))
    }
}

/// Reduce stationary noise by at most `reduction_db`, preserving sample count.
///
/// Intended for 16 kHz mono audio. The reduction is deliberately bounded to
/// avoid the metallic artifacts caused by aggressive spectral subtraction.
pub fn reduce_stationary_noise(samples: &[f32], reduction_db: f32) -> Result<Vec<f32>> {
    anyhow::ensure!(
        reduction_db.is_finite() && (0.0..=18.0).contains(&reduction_db),
        "noise reduction must be between 0 and 18 dB"
    );
    anyhow::ensure!(
        samples.iter().all(|sample| sample.is_finite()),
        "audio contains non-finite samples"
    );
    if samples.is_empty() || reduction_db == 0.0 {
        return Ok(samples.to_vec());
    }

    let window: Vec<f32> = (0..FFT_SIZE)
        .map(|index| {
            let phase = 2.0 * std::f32::consts::PI * index as f32 / FFT_SIZE as f32;
            (0.5 - 0.5 * phase.cos()).sqrt()
        })
        .collect();
    let frame_count = samples.len().div_ceil(HOP_SIZE);
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(FFT_SIZE);
    let inverse = planner.plan_fft_inverse(FFT_SIZE);
    let mut spectra = Vec::with_capacity(frame_count);
    let mut energies = Vec::with_capacity(frame_count);

    for frame_index in 0..frame_count {
        let start = frame_index * HOP_SIZE;
        let mut frame = forward.make_input_vec();
        for (offset, value) in frame.iter_mut().enumerate() {
            *value = samples.get(start + offset).copied().unwrap_or(0.0) * window[offset];
        }
        let mut spectrum = forward.make_output_vec();
        forward
            .process(&mut frame, &mut spectrum)
            .context("stationary-noise forward FFT failed")?;
        let energy = spectrum.iter().map(|bin| bin.norm_sqr()).sum::<f32>();
        energies.push((energy, frame_index));
        spectra.push(spectrum);
    }

    energies.sort_by(|left, right| left.0.total_cmp(&right.0));
    let noise_frame_count = ((frame_count as f32 * NOISE_FRAME_FRACTION).ceil() as usize)
        .max(MIN_NOISE_FRAMES)
        .min(frame_count);
    let bin_count = FFT_SIZE / 2 + 1;
    let mut noise_power = vec![0.0_f32; bin_count];
    for &(_, frame_index) in energies.iter().take(noise_frame_count) {
        for (noise, bin) in noise_power.iter_mut().zip(&spectra[frame_index]) {
            *noise += bin.norm_sqr();
        }
    }
    for noise in &mut noise_power {
        *noise /= noise_frame_count as f32;
    }

    let minimum_gain = 10.0_f32.powf(-reduction_db / 20.0);
    let mut previous_gain = vec![1.0_f32; bin_count];
    let mut output = vec![0.0_f32; samples.len() + FFT_SIZE];
    let mut weight = vec![0.0_f32; output.len()];

    for (frame_index, spectrum) in spectra.iter_mut().enumerate() {
        let mut gains = Vec::with_capacity(bin_count);
        for (bin, &noise) in spectrum.iter().zip(&noise_power) {
            let power = bin.norm_sqr().max(POWER_EPSILON);
            let estimated_signal = (power - noise).max(0.0);
            gains.push((estimated_signal / power).sqrt().max(minimum_gain));
        }

        // Smooth adjacent frequency bins, then time, to suppress isolated
        // narrow notches (the common "musical noise" failure mode).
        let unsmoothed = gains.clone();
        for (index, gain) in gains.iter_mut().enumerate() {
            let first = index.saturating_sub(2);
            let last = (index + 2).min(bin_count - 1);
            *gain = unsmoothed[first..=last].iter().sum::<f32>() / (last - first + 1) as f32;
            *gain = (0.65 * *gain + 0.35 * previous_gain[index]).clamp(minimum_gain, 1.0);
        }
        previous_gain.copy_from_slice(&gains);
        for (bin, gain) in spectrum.iter_mut().zip(gains) {
            *bin *= gain;
        }

        let mut frame = inverse.make_output_vec();
        inverse
            .process(spectrum, &mut frame)
            .context("stationary-noise inverse FFT failed")?;
        let start = frame_index * HOP_SIZE;
        for offset in 0..FFT_SIZE {
            let position = start + offset;
            if position >= output.len() {
                break;
            }
            output[position] += frame[offset] * window[offset] / FFT_SIZE as f32;
            weight[position] += window[offset] * window[offset];
        }
    }

    output.truncate(samples.len());
    for (index, sample) in output.iter_mut().enumerate() {
        if weight[index] > 1.0e-6 {
            *sample /= weight[index];
        } else {
            *sample = samples[index];
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
    }

    fn deterministic_noise(len: usize) -> Vec<f32> {
        let mut state = 0x1234_5678_u32;
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state as f32 / u32::MAX as f32 * 2.0 - 1.0) * 0.02
            })
            .collect()
    }

    #[test]
    fn empty_and_zero_reduction_are_identity() {
        assert!(reduce_stationary_noise(&[], 6.0).unwrap().is_empty());
        let samples = [0.1, -0.2, 0.3];
        assert_eq!(reduce_stationary_noise(&samples, 0.0).unwrap(), samples);
    }

    #[test]
    fn disabled_stt_cleanup_borrows_bit_for_bit_input() {
        let samples = [0.1, -0.2, 0.3];
        let prepared = prepare_for_stt(&samples, false).unwrap();
        assert!(matches!(prepared, Cow::Borrowed(_)));
        assert_eq!(prepared.as_ptr(), samples.as_ptr());
        assert_eq!(prepared.as_ref(), samples);
    }

    #[test]
    fn enabled_stt_cleanup_uses_fixed_preset_and_preserves_input() {
        let samples = deterministic_noise(16_123);
        let original = samples.clone();
        let prepared = prepare_for_stt(&samples, true).unwrap();
        assert!(matches!(prepared, Cow::Owned(_)));
        assert_eq!(prepared.len(), samples.len());
        assert_eq!(samples, original);
    }

    #[test]
    fn rejects_invalid_inputs() {
        assert!(reduce_stationary_noise(&[f32::NAN], 6.0).is_err());
        assert!(reduce_stationary_noise(&[0.0], 19.0).is_err());
    }

    #[test]
    fn preserves_length_and_finite_samples() {
        let samples = deterministic_noise(16_123);
        let output = reduce_stationary_noise(&samples, 6.0).unwrap();
        assert_eq!(output.len(), samples.len());
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn attenuates_stationary_noise_near_requested_limit() {
        let samples = deterministic_noise(32_000);
        let output = reduce_stationary_noise(&samples, 6.0).unwrap();
        let attenuation_db = 20.0 * (rms(&samples) / rms(&output)).log10();
        assert!((4.0..=7.0).contains(&attenuation_db), "{attenuation_db} dB");
    }

    #[test]
    fn preserves_a_tone_above_the_learned_noise() {
        let mut samples = deterministic_noise(32_000);
        for (index, sample) in samples.iter_mut().enumerate().skip(8_000) {
            *sample += 0.20 * (2.0 * std::f32::consts::PI * 440.0 * index as f32 / 16_000.0).sin();
        }
        let output = reduce_stationary_noise(&samples, 6.0).unwrap();
        let input_tone_rms = rms(&samples[16_000..]);
        let output_tone_rms = rms(&output[16_000..]);
        assert!(output_tone_rms / input_tone_rms > 0.90);
    }
}
