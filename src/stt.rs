use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result};
#[cfg(feature = "gpu")]
use ort::ep::{CUDA, ExecutionProvider};
use transcribe_rs::onnx::Quantization;
use transcribe_rs::onnx::moonshine::{MoonshineModel, MoonshineVariant};
use transcribe_rs::onnx::parakeet::{ParakeetModel, ParakeetParams};
#[cfg(feature = "whisper")]
use transcribe_rs::whisper_cpp::{WhisperEngine, WhisperInferenceParams};
use transcribe_rs::{SpeechModel, TranscribeOptions};

pub const SAMPLE_RATE: u32 = 16_000;

/// ONNX Runtime execution preference for Parakeet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Acceleration {
    Cpu,
    Cuda,
    /// Vulkan EP plugin (onnx-vulkan-rs) sull'encoder Parakeet, cross-vendor.
    Vulkan,
}

impl Acceleration {
    /// GPU builds prefer their GPU backend; regular builds remain CPU-only.
    pub const fn default_for_build() -> Self {
        if cfg!(feature = "parakeet-vulkan") {
            Self::Vulkan
        } else if cfg!(feature = "gpu") {
            Self::Cuda
        } else {
            Self::Cpu
        }
    }
}

impl std::fmt::Display for Acceleration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cpu => f.write_str("cpu"),
            Self::Cuda => f.write_str("cuda"),
            Self::Vulkan => f.write_str("vulkan"),
        }
    }
}

pub struct Transcription {
    pub text: String,
    /// Duration of the input audio in seconds.
    pub audio_secs: f32,
    /// Wall-clock preprocessing time in seconds.
    pub preprocess_secs: f32,
    /// Wall-clock model inference time in seconds, excluding preprocessing.
    pub infer_secs: f32,
}

impl Transcription {
    /// Real-time factor: inference time / audio time (lower is better).
    pub fn rtf(&self) -> f32 {
        if self.audio_secs > 0.0 {
            (self.preprocess_secs + self.infer_secs) / self.audio_secs
        } else {
            0.0
        }
    }

    pub fn preprocess_rtf(&self) -> f32 {
        if self.audio_secs > 0.0 {
            self.preprocess_secs / self.audio_secs
        } else {
            0.0
        }
    }
}

enum Engine {
    Parakeet(Box<ParakeetModel>),
    #[cfg(feature = "whisper")]
    Whisper(Box<WhisperEngine>),
    Moonshine(Box<MoonshineModel>),
}

pub struct Transcriber {
    engine: Engine,
    acceleration: Acceleration,
}

impl Transcriber {
    /// Load Parakeet int8 with the selected ONNX Runtime backend.
    ///
    /// A CUDA request first validates that the execution provider can register.
    /// Any CUDA initialization/model-load failure is logged and retried on CPU.
    pub fn load_best(acceleration: Acceleration) -> Result<Self> {
        Self::load_with_acceleration(&crate::models::ensure_model()?, acceleration)
    }

    /// Load the Parakeet int8 model from `model_dir` and warm it up.
    pub fn load_with_acceleration(model_dir: &Path, requested: Acceleration) -> Result<Self> {
        if requested == Acceleration::Cuda {
            #[cfg(feature = "gpu")]
            {
                if let Err(error) = probe_cuda() {
                    tracing::warn!(
                        "ONNX Runtime CUDA unavailable ({error:#}); falling back to CPU"
                    );
                    return Self::load_parakeet(model_dir, Acceleration::Cpu);
                }

                match Self::load_parakeet(model_dir, Acceleration::Cuda) {
                    Ok(transcriber) => return Ok(transcriber),
                    Err(error) => {
                        tracing::warn!("Parakeet CUDA load failed ({error:#}); falling back to CPU")
                    }
                }
            }

            #[cfg(not(feature = "gpu"))]
            tracing::warn!(
                "--gpu requested, but this binary was built without `--features gpu`; \
                 falling back to CPU"
            );
        }

        if requested == Acceleration::Vulkan {
            #[cfg(feature = "parakeet-vulkan")]
            match Self::load_parakeet(model_dir, Acceleration::Vulkan) {
                Ok(transcriber) => return Ok(transcriber),
                Err(error) => {
                    tracing::warn!("Parakeet Vulkan load failed ({error:#}); falling back to CPU")
                }
            }

            #[cfg(not(feature = "parakeet-vulkan"))]
            tracing::warn!(
                "vulkan requested, but this binary was built without \
                 `--features parakeet-vulkan`; falling back to CPU"
            );
        }

        Self::load_parakeet(model_dir, Acceleration::Cpu)
    }

    fn load_parakeet(model_dir: &Path, acceleration: Acceleration) -> Result<Self> {
        transcribe_rs::set_ort_accelerator(match acceleration {
            Acceleration::Cpu => transcribe_rs::OrtAccelerator::CpuOnly,
            Acceleration::Cuda => transcribe_rs::OrtAccelerator::Cuda,
            Acceleration::Vulkan => transcribe_rs::OrtAccelerator::Vulkan,
        });

        let start = Instant::now();
        // Experiment hook: PARAKEET_QUANT=fp32 loads the fp32 model files instead of int8.
        let quant = match std::env::var("PARAKEET_QUANT").as_deref() {
            Ok("fp32") => Quantization::FP32,
            _ => Quantization::Int8,
        };
        let model = ParakeetModel::load(model_dir, &quant)
            .with_context(|| format!("failed to load model from {}", model_dir.display()))?;
        let transcriber = Self::warm_up(Engine::Parakeet(Box::new(model)), acceleration)?;
        tracing::info!(
            secs = start.elapsed().as_secs_f32(),
            backend = %acceleration,
            "parakeet model loaded and warmed up"
        );
        Ok(transcriber)
    }

    /// Load a Whisper GGML/GGUF model file (e.g. ggml-large-v3-turbo-q5_0.bin).
    #[cfg(feature = "whisper")]
    pub fn load_whisper(model_path: &Path) -> Result<Self> {
        let start = Instant::now();
        let engine = WhisperEngine::load(model_path)
            .with_context(|| format!("failed to load whisper model {}", model_path.display()))?;
        let transcriber = Self::warm_up(Engine::Whisper(Box::new(engine)), Acceleration::Cpu)?;
        tracing::info!(
            secs = start.elapsed().as_secs_f32(),
            "whisper model loaded and warmed up"
        );
        Ok(transcriber)
    }

    /// Load a Moonshine base model directory (English-only, ~62M params).
    pub fn load_moonshine(model_dir: &Path) -> Result<Self> {
        let start = Instant::now();
        let model =
            MoonshineModel::load(model_dir, MoonshineVariant::Base, &Quantization::default())
                .with_context(|| {
                    format!("failed to load moonshine model {}", model_dir.display())
                })?;
        let transcriber = Self::warm_up(Engine::Moonshine(Box::new(model)), Acceleration::Cpu)?;
        tracing::info!(
            secs = start.elapsed().as_secs_f32(),
            "moonshine model loaded and warmed up"
        );
        Ok(transcriber)
    }

    fn warm_up(engine: Engine, acceleration: Acceleration) -> Result<Self> {
        let mut transcriber = Self {
            engine,
            acceleration,
        };
        // 1 s of silence: whisper.cpp rejects inputs shorter than ~1 s.
        transcriber.transcribe(&vec![0.0; SAMPLE_RATE as usize])?;
        Ok(transcriber)
    }

    pub fn acceleration(&self) -> Acceleration {
        self.acceleration
    }

    /// Transcribe 16 kHz mono f32 samples in [-1.0, 1.0].
    pub fn transcribe(&mut self, samples: &[f32]) -> Result<Transcription> {
        let audio_secs = samples.len() as f32 / SAMPLE_RATE as f32;
        let preprocess_start = Instant::now();
        let trimmed = crate::audio::trim_silence(samples);
        let preprocess_secs = preprocess_start.elapsed().as_secs_f32();
        let infer_start = Instant::now();
        let result = match &mut self.engine {
            Engine::Parakeet(model) => model.transcribe_with(&trimmed, &ParakeetParams::default()),
            #[cfg(feature = "whisper")]
            Engine::Whisper(engine) => {
                engine.transcribe_with(&trimmed, &WhisperInferenceParams::default())
            }
            Engine::Moonshine(model) => model.transcribe(&trimmed, &TranscribeOptions::default()),
        }
        .context("transcription failed")?;
        Ok(Transcription {
            text: result.text.trim().to_string(),
            audio_secs,
            preprocess_secs,
            infer_secs: infer_start.elapsed().as_secs_f32(),
        })
    }
}

/// Validate that the CUDA EP and its native dependencies can be registered.
///
/// `transcribe-rs` deliberately configures ORT providers to fail silently so
/// CPU can handle unsupported graph nodes. This explicit probe lets the CLI
/// distinguish a usable CUDA runtime from a complete provider startup failure.
#[cfg(feature = "gpu")]
fn probe_cuda() -> Result<()> {
    let mut builder = ort::session::Session::builder().context("cannot initialize ONNX Runtime")?;
    CUDA::default()
        .register(&mut builder)
        .map_err(|error| anyhow::anyhow!("{error}"))
        .context("cannot register the ONNX Runtime CUDA execution provider")
}

#[cfg(test)]
mod tests {
    use super::Acceleration;

    #[test]
    fn acceleration_labels_are_stable() {
        assert_eq!(Acceleration::Cpu.to_string(), "cpu");
        assert_eq!(Acceleration::Cuda.to_string(), "cuda");
    }

    #[test]
    fn build_default_matches_gpu_feature() {
        let expected = if cfg!(feature = "gpu") {
            Acceleration::Cuda
        } else {
            Acceleration::Cpu
        };
        assert_eq!(Acceleration::default_for_build(), expected);
    }
}
