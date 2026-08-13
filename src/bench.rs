use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};

use crate::{audio, models, stt};

struct SampleResult {
    scenario: String,
    name: String,
    errors: usize,
    reference_words: usize,
    wer: f32,
    rtf: f32,
    preprocess_rtf: f32,
    audio_secs: f32,
    clipped_ratio: f32,
    sample_count: usize,
    non_finite_samples: usize,
}

struct ValidatedSample {
    scenario: String,
    name: String,
    reference: String,
    samples: Vec<f32>,
    stats: audio::AudioStats,
}

/// Run the benchmark recursively over every WAV in `dir` (expects a sibling
/// `.txt` reference transcript per file). A WAV directly under `dir` belongs
/// to the `default` scenario; nested directory names identify other scenarios.
///
/// `whisper` / `moonshine`: benchmark that model instead of the default
/// Parakeet engine (mutually exclusive).
pub fn run(
    dir: &Path,
    whisper: Option<&Path>,
    moonshine: Option<&Path>,
    acceleration: stt::Acceleration,
    validate_only: bool,
    streaming: bool,
) -> Result<()> {
    anyhow::ensure!(
        whisper.is_none() || moonshine.is_none(),
        "--whisper and --moonshine are mutually exclusive"
    );
    let mut wavs = collect_wavs(dir)?;
    wavs.sort();
    anyhow::ensure!(!wavs.is_empty(), "no .wav files in {}", dir.display());

    let validated = validate_samples(dir, &wavs)?;
    if validate_only {
        print_validation(&validated);
        return Ok(());
    }

    let load_start = Instant::now();
    let mut transcriber = match (whisper, moonshine) {
        #[cfg(feature = "whisper")]
        (Some(model_path), _) => stt::Transcriber::load_whisper(model_path)?,
        #[cfg(not(feature = "whisper"))]
        (Some(_), _) => anyhow::bail!(
            "this build has no whisper support (rebuild with --features whisper; needs cmake)"
        ),
        (_, Some(model_dir)) => stt::Transcriber::load_moonshine(model_dir)?,
        _ => stt::Transcriber::load_with_acceleration(&models::ensure_model()?, acceleration)?,
    };
    let load_secs = load_start.elapsed().as_secs_f32();
    let effective_acceleration = transcriber.acceleration();
    eprintln!("ONNX Runtime backend: {effective_acceleration}");

    // Warm-up: the first inference pays one-time initialization costs.
    let warm_start = Instant::now();
    transcriber.transcribe(&vec![0.0_f32; stt::SAMPLE_RATE as usize])?;
    let first_infer_secs = warm_start.elapsed().as_secs_f32();

    let mut results = Vec::with_capacity(validated.len());
    println!(
        "{:<16} {:<24} {:>7} {:>7} {:>8} {:>7}",
        "scenario", "sample", "wer%", "rtf", "audio_s", "clip%"
    );
    for sample in validated {
        let out = if streaming {
            transcribe_in_segments(&mut transcriber, &sample.samples)?
        } else {
            transcriber.transcribe(&sample.samples)?
        };
        let (errors, reference_words) = word_error_counts(&sample.reference, &out.text);
        let wer = error_rate(errors, reference_words);
        println!(
            "{:<16} {:<24} {:>6.1} {:>7.3} {:>8.2} {:>6.2}",
            sample.scenario,
            sample.name,
            wer * 100.0,
            out.rtf(),
            out.audio_secs,
            sample.stats.clipped_ratio() * 100.0
        );
        results.push(SampleResult {
            scenario: sample.scenario,
            name: sample.name,
            errors,
            reference_words,
            wer,
            rtf: out.rtf(),
            preprocess_rtf: out.preprocess_rtf(),
            audio_secs: out.audio_secs,
            clipped_ratio: sample.stats.clipped_ratio(),
            sample_count: sample.stats.sample_count,
            non_finite_samples: sample.stats.non_finite_samples,
        });
    }

    let scenarios: BTreeMap<&str, Vec<&SampleResult>> =
        results
            .iter()
            .fold(BTreeMap::new(), |mut scenarios, result| {
                scenarios
                    .entry(result.scenario.as_str())
                    .or_default()
                    .push(result);
                scenarios
            });
    for (scenario, scenario_results) in scenarios {
        let summary = summarize(&scenario_results);
        println!(
            "SCENARIO name={} samples={} mean_wer={:.4} micro_wer={:.4} mean_rtf={:.4} clipping={:.4} preprocess_rtf={:.6} sample_count={} non_finite={}",
            scenario,
            scenario_results.len(),
            summary.mean_wer,
            summary.micro_wer,
            summary.mean_rtf,
            summary.mean_clipped_ratio,
            summary.mean_preprocess_rtf,
            summary.sample_count,
            summary.non_finite_samples
        );
    }

    let all_results: Vec<&SampleResult> = results.iter().collect();
    let summary = summarize(&all_results);
    let total_audio = results.iter().map(|r| r.audio_secs).sum::<f32>();
    let worst = results
        .iter()
        .max_by(|a, b| a.wer.total_cmp(&b.wer))
        .expect("results is non-empty");

    println!("---");
    println!(
        "samples: {} | total audio: {:.1}s | worst: {}/{} ({:.1}%)",
        results.len(),
        total_audio,
        worst.scenario,
        worst.name,
        worst.wer * 100.0
    );
    // Machine-readable summary consumed by the autoresearch loop. Existing
    // field names remain stable; new metrics are appended.
    println!(
        "BENCH backend={} mean_wer={:.4} micro_wer={:.4} mean_rtf={:.4} preprocess_rtf={:.6} clipping={:.4} load_secs={:.2} first_infer_secs={:.2} samples={} sample_count={} non_finite={}",
        effective_acceleration,
        summary.mean_wer,
        summary.micro_wer,
        summary.mean_rtf,
        summary.mean_preprocess_rtf,
        summary.mean_clipped_ratio,
        load_secs,
        first_infer_secs,
        results.len(),
        summary.sample_count,
        summary.non_finite_samples
    );
    Ok(())
}

/// Transcribe a sample the way the daemon does with `streaming_commit`:
/// cut at every pause [`crate::streaming::next_cut`] finds, transcribe the
/// pieces separately and join them. Only the text differs from a one-pass
/// run — the timings are the sum of the pieces, which is what the user
/// would pay in total (though most of it before the take even ends).
fn transcribe_in_segments(
    transcriber: &mut stt::Transcriber,
    samples: &[f32],
) -> Result<stt::Transcription> {
    let mut out = stt::Transcription {
        text: String::new(),
        audio_secs: 0.0,
        preprocess_secs: 0.0,
        infer_secs: 0.0,
    };
    let mut from = 0;
    while let Some(cut) = crate::streaming::next_cut(samples, from) {
        let piece = transcriber.transcribe(&samples[from..cut])?;
        out.text = crate::streaming::join(&out.text, &piece.text);
        out.audio_secs += piece.audio_secs;
        out.preprocess_secs += piece.preprocess_secs;
        out.infer_secs += piece.infer_secs;
        from = cut;
    }
    let tail = transcriber.transcribe(&samples[from..])?;
    out.text = crate::streaming::join(&out.text, &tail.text);
    out.audio_secs += tail.audio_secs;
    out.preprocess_secs += tail.preprocess_secs;
    out.infer_secs += tail.infer_secs;
    Ok(out)
}

#[derive(Debug, PartialEq)]
struct Summary {
    mean_wer: f32,
    micro_wer: f32,
    mean_rtf: f32,
    mean_preprocess_rtf: f32,
    mean_clipped_ratio: f32,
    sample_count: usize,
    non_finite_samples: usize,
}

fn summarize(results: &[&SampleResult]) -> Summary {
    let count = results.len() as f32;
    let errors = results.iter().map(|result| result.errors).sum();
    let reference_words = results.iter().map(|result| result.reference_words).sum();
    Summary {
        mean_wer: results.iter().map(|result| result.wer).sum::<f32>() / count,
        micro_wer: error_rate(errors, reference_words),
        mean_rtf: results.iter().map(|result| result.rtf).sum::<f32>() / count,
        mean_preprocess_rtf: results
            .iter()
            .map(|result| result.preprocess_rtf)
            .sum::<f32>()
            / count,
        mean_clipped_ratio: results
            .iter()
            .map(|result| result.clipped_ratio)
            .sum::<f32>()
            / count,
        sample_count: results.iter().map(|result| result.sample_count).sum(),
        non_finite_samples: results.iter().map(|result| result.non_finite_samples).sum(),
    }
}

fn validate_samples(root: &Path, wavs: &[PathBuf]) -> Result<Vec<ValidatedSample>> {
    wavs.iter()
        .map(|wav| {
            let reference_path = wav.with_extension("txt");
            let reference = std::fs::read_to_string(&reference_path).with_context(|| {
                format!(
                    "missing or unreadable reference transcript {} for {}",
                    reference_path.display(),
                    wav.display()
                )
            })?;
            anyhow::ensure!(
                !normalize(&reference).is_empty(),
                "reference transcript is empty: {}",
                reference_path.display()
            );
            let samples = transcribe_rs::audio::read_wav_samples(wav)
                .with_context(|| format!("invalid benchmark WAV {}", wav.display()))?;
            anyhow::ensure!(
                !samples.is_empty(),
                "empty benchmark WAV: {}",
                wav.display()
            );
            let stats = audio::audio_stats(&samples);
            anyhow::ensure!(
                stats.non_finite_samples == 0,
                "benchmark WAV contains {} non-finite samples: {}",
                stats.non_finite_samples,
                wav.display()
            );
            Ok(ValidatedSample {
                scenario: scenario_name(root, wav),
                name: wav
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                reference,
                samples,
                stats,
            })
        })
        .collect()
}

fn print_validation(samples: &[ValidatedSample]) {
    for sample in samples {
        println!("{}", validation_record(sample));
    }
    let sample_count = samples
        .iter()
        .map(|sample| sample.stats.sample_count)
        .sum::<usize>();
    let non_finite = samples
        .iter()
        .map(|sample| sample.stats.non_finite_samples)
        .sum::<usize>();
    println!(
        "VALIDATION samples={} sample_count={} non_finite={} format=pcm_s16le_mono_16000 status=ok",
        samples.len(),
        sample_count,
        non_finite
    );
}

fn validation_record(sample: &ValidatedSample) -> String {
    format!(
        "AUDIO scenario={} sample={} rate=16000 channels=1 bits=16 sample_count={} non_finite={} duration_secs={:.4} clipping={:.6} clipped_samples={} peak={:.6} rms={:.6} dc_offset={:.6}",
        sample.scenario,
        sample.name,
        sample.stats.sample_count,
        sample.stats.non_finite_samples,
        sample.stats.sample_count as f32 / stt::SAMPLE_RATE as f32,
        sample.stats.clipped_ratio(),
        sample.stats.clipped_samples,
        sample.stats.peak,
        sample.stats.rms,
        sample.stats.dc_offset
    )
}

fn collect_wavs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut wavs = Vec::new();
    collect_wavs_into(dir, &mut wavs)?;
    Ok(wavs)
}

fn collect_wavs_into(dir: &Path, wavs: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let entry = entry.with_context(|| format!("cannot inspect entry in {}", dir.display()))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("cannot inspect {}", entry.path().display()))?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_wavs_into(&path, wavs)?;
        } else if file_type.is_file()
            && path.extension().is_some_and(|extension| extension == "wav")
        {
            wavs.push(path);
        }
    }
    Ok(())
}

fn scenario_name(root: &Path, wav: &Path) -> String {
    wav.parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(|relative| relative.to_string_lossy().into_owned())
        .unwrap_or_else(|| "default".to_string())
}

/// Word error rate: word-level Levenshtein distance / reference length.
#[cfg(test)]
fn wer(reference: &str, hypothesis: &str) -> f32 {
    let (errors, reference_words) = word_error_counts(reference, hypothesis);
    error_rate(errors, reference_words)
}

fn word_error_counts(reference: &str, hypothesis: &str) -> (usize, usize) {
    let reference = normalize(reference);
    let hypothesis = normalize(hypothesis);
    (levenshtein(&reference, &hypothesis), reference.len())
}

fn error_rate(errors: usize, reference_words: usize) -> f32 {
    if reference_words == 0 {
        f32::from(errors > 0)
    } else {
        errors as f32 / reference_words as f32
    }
}

/// Lowercase, strip punctuation, split into words. Keeps accented letters
/// so Italian/French/German/Spanish are compared fairly.
fn normalize(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(|c| c.to_lowercase())
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

fn levenshtein(a: &[String], b: &[String]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0; b.len() + 1];
    for (i, wa) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, wb) in b.iter().enumerate() {
            let cost = usize::from(wa != wb);
            curr[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(curr[j] + 1);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "grunt-bone-bench-{label}-{}-{sequence}",
            std::process::id()
        ));
        std::fs::create_dir(&path).expect("test directory should be unique");
        path
    }

    fn write_test_wav(path: &Path, sample_rate: u32) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(path, spec).expect("test WAV should be created");
        writer
            .write_sample(0_i16)
            .expect("test sample should be written");
        writer.finalize().expect("test WAV should be finalized");
    }

    fn sample(scenario: &str, errors: usize, reference_words: usize) -> SampleResult {
        SampleResult {
            scenario: scenario.to_string(),
            name: "sample".to_string(),
            errors,
            reference_words,
            wer: error_rate(errors, reference_words),
            rtf: 0.1,
            preprocess_rtf: 0.01,
            audio_secs: 1.0,
            clipped_ratio: 0.02,
            sample_count: 16_000,
            non_finite_samples: 0,
        }
    }

    #[test]
    fn wer_identical_is_zero() {
        assert_eq!(wer("Ciao, mondo!", "ciao mondo"), 0.0);
    }

    #[test]
    fn wer_counts_substitutions() {
        assert!((wer("a b c d", "a b x d") - 0.25).abs() < f32::EPSILON);
    }

    #[test]
    fn wer_empty_hypothesis_is_one() {
        assert_eq!(wer("a b", ""), 1.0);
    }

    #[test]
    fn normalize_strips_punctuation_keeps_accents() {
        assert_eq!(normalize("Perché, no?!"), vec!["perché", "no"]);
    }

    #[test]
    fn summary_reports_macro_and_micro_wer() {
        let short = sample("quiet", 1, 2);
        let long = sample("quiet", 1, 8);
        let summary = summarize(&[&short, &long]);
        assert!((summary.mean_wer - 0.3125).abs() < f32::EPSILON);
        assert!((summary.micro_wer - 0.2).abs() < f32::EPSILON);
        assert!((summary.mean_rtf - 0.1).abs() < f32::EPSILON);
        assert!((summary.mean_preprocess_rtf - 0.01).abs() < f32::EPSILON);
        assert!((summary.mean_clipped_ratio - 0.02).abs() < f32::EPSILON);
        assert_eq!(summary.sample_count, 32_000);
        assert_eq!(summary.non_finite_samples, 0);
    }

    #[test]
    fn scenario_uses_relative_parent_or_default() {
        let root = Path::new("bench/samples");
        assert_eq!(
            scenario_name(root, Path::new("bench/samples/en.wav")),
            "default"
        );
        assert_eq!(
            scenario_name(root, Path::new("bench/samples/mic/noisy/it.wav")),
            "mic/noisy"
        );
    }

    #[test]
    fn validation_rejects_missing_reference() {
        let root = temp_dir("missing-reference");
        let wav = root.join("sample.wav");
        write_test_wav(&wav, 16_000);

        let error = validate_samples(&root, &[wav])
            .err()
            .expect("missing reference must fail validation");
        assert!(
            error
                .to_string()
                .contains("missing or unreadable reference")
        );

        std::fs::remove_dir_all(root).expect("test directory should be removable");
    }

    #[test]
    fn validation_rejects_wrong_sample_rate() {
        let root = temp_dir("wrong-rate");
        let wav = root.join("sample.wav");
        write_test_wav(&wav, 8_000);
        std::fs::write(root.join("sample.txt"), "test reference\n")
            .expect("test reference should be written");

        let error = validate_samples(&root, &[wav])
            .err()
            .expect("wrong sample rate must fail validation");
        assert!(error.to_string().contains("invalid benchmark WAV"));

        std::fs::remove_dir_all(root).expect("test directory should be removable");
    }

    #[test]
    fn validation_record_reports_signal_quality_metrics() {
        let sample = ValidatedSample {
            scenario: "stationary-low".to_string(),
            name: "it_01".to_string(),
            reference: "test reference".to_string(),
            samples: vec![0.0; 16_000],
            stats: audio::AudioStats {
                sample_count: 16_000,
                non_finite_samples: 0,
                clipped_samples: 2,
                peak: 0.75,
                rms: 0.125,
                dc_offset: -0.001,
            },
        };

        assert_eq!(
            validation_record(&sample),
            "AUDIO scenario=stationary-low sample=it_01 rate=16000 channels=1 bits=16 sample_count=16000 non_finite=0 duration_secs=1.0000 clipping=0.000125 clipped_samples=2 peak=0.750000 rms=0.125000 dc_offset=-0.001000"
        );
    }
}
