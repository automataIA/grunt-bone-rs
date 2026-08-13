use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use nnnoiseless::DenoiseState;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

const INPUT_RATE: u32 = 48_000;
const OUTPUT_RATE: u32 = 16_000;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().map(PathBuf::from).context(
        "usage: cargo run --release --manifest-path bench/rnnoise-spike/Cargo.toml -- INPUT_DIR OUTPUT_DIR",
    )?;
    if first == Path::new("--validate-only") {
        let input = args
            .next()
            .map(PathBuf::from)
            .context("--validate-only requires INPUT_DIR")?;
        anyhow::ensure!(args.next().is_none(), "unexpected extra argument");
        return validate_corpus(&input);
    }
    if first == Path::new("--match-pair") {
        let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
        anyhow::ensure!(
            paths.len() == 4,
            "--match-pair requires INPUT_A INPUT_B OUTPUT_A OUTPUT_B"
        );
        return match_pair(&paths[0], &paths[1], &paths[2], &paths[3]);
    }
    if first == Path::new("--resample-tree") {
        let input = args
            .next()
            .map(PathBuf::from)
            .context("--resample-tree requires INPUT_DIR OUTPUT_DIR")?;
        let output = args
            .next()
            .map(PathBuf::from)
            .context("--resample-tree requires INPUT_DIR OUTPUT_DIR")?;
        anyhow::ensure!(args.next().is_none(), "unexpected extra argument");
        return resample_tree(&input, &output);
    }
    let input = first;
    let output = args.next().map(PathBuf::from).context(
        "usage: cargo run --release --manifest-path bench/rnnoise-spike/Cargo.toml -- INPUT_DIR OUTPUT_DIR",
    )?;
    anyhow::ensure!(args.next().is_none(), "unexpected extra argument");
    run_bakeoff(&input, &output)
}

fn resample_tree(input: &Path, output: &Path) -> Result<()> {
    anyhow::ensure!(
        input.is_dir(),
        "input is not a directory: {}",
        input.display()
    );
    anyhow::ensure!(
        !output.exists(),
        "refusing to overwrite existing output: {}",
        output.display()
    );
    let mut wavs = Vec::new();
    collect_wavs(input, &mut wavs)?;
    wavs.sort();
    anyhow::ensure!(
        !wavs.is_empty(),
        "no WAV files found under {}",
        input.display()
    );

    for wav in &wavs {
        let relative = wav.strip_prefix(input).context("input path escaped root")?;
        let reference = wav.with_extension("txt");
        anyhow::ensure!(
            reference.is_file(),
            "missing reference: {}",
            reference.display()
        );
        let samples = read_pcm16_mono_48k(wav)?;
        let resampled = resample_48k_to_16k(&samples)?;
        write_pair(output, relative, &reference, &resampled, OUTPUT_RATE)?;
    }
    println!(
        "RESAMPLE files={} input_rate={} output_rate={} status=ok",
        wavs.len(),
        INPUT_RATE,
        OUTPUT_RATE
    );
    Ok(())
}

fn run_bakeoff(input: &Path, output: &Path) -> Result<()> {
    anyhow::ensure!(
        input.is_dir(),
        "input is not a directory: {}",
        input.display()
    );
    anyhow::ensure!(
        !output.exists(),
        "refusing to overwrite existing output: {}",
        output.display()
    );

    let mut wavs = Vec::new();
    collect_wavs(input, &mut wavs)?;
    wavs.sort();
    anyhow::ensure!(
        !wavs.is_empty(),
        "no WAV files found under {}",
        input.display()
    );

    let raw_root = output.join("raw-16k");
    let denoised_48k_root = output.join("rnnoise-48k");
    let denoised_16k_root = output.join("rnnoise-16k");
    fs::create_dir_all(&raw_root)?;
    fs::create_dir_all(&denoised_48k_root)?;
    fs::create_dir_all(&denoised_16k_root)?;

    let started = Instant::now();
    let mut total_samples = 0_usize;
    for wav in &wavs {
        let relative = wav.strip_prefix(input).context("input path escaped root")?;
        let reference = wav.with_extension("txt");
        anyhow::ensure!(
            reference.is_file(),
            "missing reference: {}",
            reference.display()
        );
        let samples = read_pcm16_mono_48k(wav)?;
        total_samples += samples.len();

        let raw_16k = resample_48k_to_16k(&samples)?;
        let denoised_48k = denoise(&samples);
        let denoised_16k = resample_48k_to_16k(&denoised_48k)?;

        write_pair(&raw_root, relative, &reference, &raw_16k, OUTPUT_RATE)?;
        write_pair(
            &denoised_48k_root,
            relative,
            &reference,
            &denoised_48k,
            INPUT_RATE,
        )?;
        write_pair(
            &denoised_16k_root,
            relative,
            &reference,
            &denoised_16k,
            OUTPUT_RATE,
        )?;
    }

    let elapsed = started.elapsed().as_secs_f64();
    let audio_secs = total_samples as f64 / INPUT_RATE as f64;
    println!(
        "RNNOISE files={} audio_secs={audio_secs:.3} elapsed_secs={elapsed:.6} rtf={:.6}",
        wavs.len(),
        elapsed / audio_secs
    );
    println!("RAW_16K {}", raw_root.display());
    println!("RNNOISE_48K {}", denoised_48k_root.display());
    println!("RNNOISE_16K {}", denoised_16k_root.display());
    Ok(())
}

fn validate_corpus(input: &Path) -> Result<()> {
    anyhow::ensure!(
        input.is_dir(),
        "input is not a directory: {}",
        input.display()
    );
    let mut wavs = Vec::new();
    collect_wavs(input, &mut wavs)?;
    wavs.sort();
    anyhow::ensure!(
        !wavs.is_empty(),
        "no WAV files found under {}",
        input.display()
    );
    let mut total_samples = 0_usize;
    let mut clipped_samples = 0_usize;
    for wav in &wavs {
        let reference = wav.with_extension("txt");
        anyhow::ensure!(
            reference.is_file(),
            "missing reference: {}",
            reference.display()
        );
        anyhow::ensure!(
            !fs::read_to_string(&reference)?.trim().is_empty(),
            "empty reference: {}",
            reference.display()
        );
        let samples = read_pcm16_mono_48k(wav)?;
        total_samples += samples.len();
        clipped_samples += samples
            .iter()
            .filter(|sample| sample.abs() >= i16::MAX as f32)
            .count();
    }
    let clipped_ratio = clipped_samples as f64 / total_samples as f64;
    anyhow::ensure!(
        clipped_ratio <= 0.001,
        "clipping {:.4}% exceeds the 0.1% corpus limit",
        clipped_ratio * 100.0
    );
    println!(
        "VALIDATION files={} sample_rate={} channels=1 bits=16 audio_secs={:.3} clipped_samples={} clipped_ratio={:.8} status=ok",
        wavs.len(),
        INPUT_RATE,
        total_samples as f64 / INPUT_RATE as f64,
        clipped_samples,
        clipped_ratio
    );
    Ok(())
}

fn collect_wavs(dir: &Path, output: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            collect_wavs(&path, output)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
        {
            output.push(path);
        }
    }
    Ok(())
}

fn read_pcm16_mono_48k(path: &Path) -> Result<Vec<f32>> {
    let (samples, sample_rate) = read_pcm16_mono(path)?;
    anyhow::ensure!(
        sample_rate == INPUT_RATE,
        "expected PCM16 mono 48000 Hz: {}",
        path.display()
    );
    Ok(samples)
}

fn read_pcm16_mono(path: &Path) -> Result<(Vec<f32>, u32)> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("cannot read WAV: {}", path.display()))?;
    let spec = reader.spec();
    anyhow::ensure!(
        spec.channels == 1
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "expected PCM16 mono WAV: {}",
        path.display()
    );
    let samples = reader
        .samples::<i16>()
        .map(|sample| sample.map(|value| value as f32))
        .collect::<Result<Vec<_>, _>>()
        .with_context(|| format!("invalid PCM data: {}", path.display()))?;
    Ok((samples, spec.sample_rate))
}

fn match_pair(input_a: &Path, input_b: &Path, output_a: &Path, output_b: &Path) -> Result<()> {
    anyhow::ensure!(
        !output_a.exists() && !output_b.exists(),
        "refusing to overwrite {} or {}",
        output_a.display(),
        output_b.display()
    );
    let (mut samples_a, rate_a) = read_pcm16_mono(input_a)?;
    let (mut samples_b, rate_b) = read_pcm16_mono(input_b)?;
    anyhow::ensure!(
        rate_a == rate_b && samples_a.len() == samples_b.len(),
        "pair must have the same sample rate and length"
    );
    let rms_a = energetic_rms(&samples_a, rate_a)?;
    let rms_b = energetic_rms(&samples_b, rate_b)?;
    let target = rms_a.min(rms_b);
    let gain_a = target / rms_a;
    let gain_b = target / rms_b;
    samples_a.iter_mut().for_each(|sample| *sample *= gain_a);
    samples_b.iter_mut().for_each(|sample| *sample *= gain_b);

    for output in [output_a, output_b] {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
    }
    write_wav(output_a, &samples_a, rate_a)?;
    write_wav(output_b, &samples_b, rate_b)?;
    println!(
        "MATCH sample_rate={} energetic_rms={target:.3} gain_a={gain_a:.6} gain_b={gain_b:.6}",
        rate_a
    );
    Ok(())
}

fn energetic_rms(samples: &[f32], sample_rate: u32) -> Result<f32> {
    anyhow::ensure!(!samples.is_empty(), "cannot volume-match empty audio");
    let frame_size = (sample_rate as usize / 20).max(1);
    let mut frames: Vec<(f32, &[f32])> = samples
        .chunks(frame_size)
        .map(|frame| {
            let mean_square =
                frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32;
            (mean_square, frame)
        })
        .collect();
    frames.sort_by(|a, b| b.0.total_cmp(&a.0));
    let keep = frames.len().div_ceil(5).max(1);
    let (sum_squares, count) =
        frames[..keep]
            .iter()
            .fold((0.0_f64, 0_usize), |(sum_squares, count), (_, frame)| {
                (
                    sum_squares
                        + frame
                            .iter()
                            .map(|sample| f64::from(*sample) * f64::from(*sample))
                            .sum::<f64>(),
                    count + frame.len(),
                )
            });
    let rms = (sum_squares / count as f64).sqrt() as f32;
    anyhow::ensure!(rms.is_finite() && rms > 0.0, "cannot match silent audio");
    Ok(rms)
}

fn denoise(samples: &[f32]) -> Vec<f32> {
    let frame_size = DenoiseState::FRAME_SIZE;
    let mut state = DenoiseState::new();
    let mut output = Vec::with_capacity(samples.len());
    let mut frame_in = vec![0.0_f32; frame_size];
    let mut frame_out = vec![0.0_f32; frame_size];

    for chunk in samples.chunks(frame_size) {
        frame_in.fill(0.0);
        frame_in[..chunk.len()].copy_from_slice(chunk);
        state.process_frame(&mut frame_out, &frame_in);
        output.extend_from_slice(&frame_out[..chunk.len()]);
    }
    output
}

fn resample_48k_to_16k(samples: &[f32]) -> Result<Vec<f32>> {
    if samples.is_empty() {
        return Ok(Vec::new());
    }
    let mut resampler = Fft::<f32>::new(
        INPUT_RATE as usize,
        OUTPUT_RATE as usize,
        1024,
        1,
        FixedSync::Input,
    )
    .context("failed to create resampler")?;
    let input = InterleavedSlice::new(samples, 1, samples.len())
        .context("failed to wrap samples for resampling")?;
    Ok(resampler
        .process_all(&input, samples.len(), None)?
        .take_data())
}

fn write_pair(
    root: &Path,
    relative_wav: &Path,
    reference: &Path,
    samples: &[f32],
    sample_rate: u32,
) -> Result<()> {
    let wav = root.join(relative_wav);
    let txt = wav.with_extension("txt");
    if let Some(parent) = wav.parent() {
        fs::create_dir_all(parent)?;
    }
    write_wav(&wav, samples, sample_rate)?;
    fs::copy(reference, &txt)
        .with_context(|| format!("cannot copy reference to {}", txt.display()))?;
    Ok(())
}

fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for sample in samples {
        anyhow::ensure!(
            sample.is_finite(),
            "non-finite output for {}",
            path.display()
        );
        writer.write_sample(sample.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denoiser_preserves_partial_frame_length_and_finite_samples() {
        let input = vec![100.0; DenoiseState::FRAME_SIZE + 17];
        let output = denoise(&input);
        assert_eq!(output.len(), input.len());
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn empty_input_is_supported() {
        assert!(denoise(&[]).is_empty());
        assert!(resample_48k_to_16k(&[]).unwrap().is_empty());
    }

    #[test]
    fn corpus_validation_and_bakeoff_are_end_to_end_and_non_destructive() {
        let root = std::env::temp_dir().join(format!(
            "grunt-bone-rnnoise-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let input = root.join("input/quiet");
        let output = root.join("output");
        fs::create_dir_all(&input).unwrap();
        let wav = input.join("it_01.wav");
        let txt = input.join("it_01.txt");
        let samples = vec![100.0; DenoiseState::FRAME_SIZE + 17];
        write_wav(&wav, &samples, INPUT_RATE).unwrap();
        fs::write(&txt, "prova uno\n").unwrap();

        validate_corpus(root.join("input").as_path()).unwrap();
        run_bakeoff(root.join("input").as_path(), &output).unwrap();
        assert!(run_bakeoff(root.join("input").as_path(), &output).is_err());

        let raw = hound::WavReader::open(output.join("raw-16k/quiet/it_01.wav")).unwrap();
        assert_eq!(raw.spec().sample_rate, OUTPUT_RATE);
        let denoised = hound::WavReader::open(output.join("rnnoise-48k/quiet/it_01.wav")).unwrap();
        assert_eq!(denoised.spec().sample_rate, INPUT_RATE);
        assert_eq!(denoised.duration(), samples.len() as u32);
        assert_eq!(fs::read_to_string(&txt).unwrap(), "prova uno\n");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn volume_matching_only_attenuates_to_common_energetic_rms() {
        let a = vec![1_000.0; 16_000];
        let b = vec![500.0; 16_000];
        let target = energetic_rms(&a, 16_000)
            .unwrap()
            .min(energetic_rms(&b, 16_000).unwrap());
        assert_eq!(target, 500.0);
        assert_eq!(target / energetic_rms(&a, 16_000).unwrap(), 0.5);
        assert_eq!(target / energetic_rms(&b, 16_000).unwrap(), 1.0);
    }

    #[test]
    fn resample_tree_preserves_layout_and_refuses_overwrite() {
        let root = std::env::temp_dir().join(format!(
            "grunt-bone-resample-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let input = root.join("input/noise-high");
        let output = root.join("output");
        fs::create_dir_all(&input).unwrap();
        write_wav(&input.join("it_01.wav"), &vec![100.0; 48_000], INPUT_RATE).unwrap();
        fs::write(input.join("it_01.txt"), "prova\n").unwrap();

        resample_tree(&root.join("input"), &output).unwrap();
        assert!(resample_tree(&root.join("input"), &output).is_err());
        let wav = hound::WavReader::open(output.join("noise-high/it_01.wav")).unwrap();
        assert_eq!(wav.spec().sample_rate, OUTPUT_RATE);
        assert_eq!(
            fs::read_to_string(output.join("noise-high/it_01.txt")).unwrap(),
            "prova\n"
        );

        fs::remove_dir_all(root).unwrap();
    }
}
