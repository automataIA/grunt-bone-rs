use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use directories::ProjectDirs;
use sha2::{Digest, Sha256};
use tracing::{info, warn};

/// Parakeet TDT 0.6B v3 int8 ONNX bundle (hosted by the Handy project).
const MODEL_URL: &str = "https://blob.handy.computer/parakeet-v3-int8.tar.gz";
const MODEL_DIR_NAME: &str = "parakeet-tdt-0.6b-v3-int8";
const MODEL_ARCHIVE_BYTES: u64 = 478_517_071;
const MODEL_ARCHIVE_SHA256: &str =
    "43d37191602727524a7d8c6da0eef11c4ba24320f5b4730f1a2497befc2efa77";
const MODEL_DOWNLOAD_ATTEMPTS: usize = 3;

/// Files that must exist for the model to be considered installed.
const REQUIRED_FILES: &[&str] = &[
    "encoder-model.int8.onnx",
    "decoder_joint-model.int8.onnx",
    "nemo128.onnx",
    "vocab.txt",
];

pub fn data_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "grunt-bone")
        .context("cannot determine platform data directory")?;
    Ok(dirs.data_dir().to_path_buf())
}

/// Return the local model directory, downloading the model on first run.
pub fn ensure_model() -> Result<PathBuf> {
    let models_dir = data_dir()?.join("models");
    let model_dir = models_dir.join(MODEL_DIR_NAME);
    if is_installed(&model_dir) {
        return Ok(model_dir);
    }

    info!(
        url = MODEL_URL,
        "model not found locally, downloading (~478 MB compressed)"
    );
    fs::create_dir_all(&models_dir)
        .with_context(|| format!("cannot create {}", models_dir.display()))?;

    let suffix = unique_install_suffix()?;
    let archive_path = models_dir.join(format!("{MODEL_DIR_NAME}.{suffix}.tar.gz.part"));
    let staging_dir = models_dir.join(format!("{MODEL_DIR_NAME}.{suffix}.installing"));
    let backup_dir = models_dir.join(format!("{MODEL_DIR_NAME}.{suffix}.invalid"));

    let install_result = (|| {
        download_verified_archive(&archive_path)?;
        unpack_model_archive(&archive_path, &staging_dir)?;

        // Another process may have completed the same first-run download while
        // this process was working. Its valid installation wins.
        if is_installed(&model_dir) {
            return Ok(());
        }
        promote_staged_model(&staging_dir, &model_dir, &backup_dir)
    })();

    let _ = fs::remove_file(&archive_path);
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    install_result?;

    info!(dir = %model_dir.display(), "model installed");
    Ok(model_dir)
}

fn unique_install_suffix() -> Result<String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock is before the Unix epoch")?
        .as_nanos();
    Ok(format!("{}-{nanos}", std::process::id()))
}

fn download_verified_archive(path: &Path) -> Result<()> {
    let mut last_error = None;
    for attempt in 1..=MODEL_DOWNLOAD_ATTEMPTS {
        let result = download_archive_once(MODEL_URL, path)
            .and_then(|()| verify_archive(path, MODEL_ARCHIVE_BYTES, MODEL_ARCHIVE_SHA256));
        match result {
            Ok(()) => return Ok(()),
            Err(error) => {
                warn!(attempt, max_attempts = MODEL_DOWNLOAD_ATTEMPTS, %error, "model download attempt failed");
                last_error = Some(error);
            }
        }
    }
    let error = last_error.context("model download failed without an error")?;
    Err(error).context(format!(
        "model download failed after {MODEL_DOWNLOAD_ATTEMPTS} attempts: {MODEL_URL}"
    ))
}

fn download_archive_once(url: &str, path: &Path) -> Result<()> {
    let response = ureq::get(url)
        .call()
        .with_context(|| format!("download failed: {url}"))?;
    let mut file = File::create(path)
        .with_context(|| format!("cannot create temporary download {}", path.display()))?;
    std::io::copy(&mut response.into_reader(), &mut file).context("model download interrupted")?;
    file.sync_all()
        .with_context(|| format!("cannot sync temporary download {}", path.display()))?;
    Ok(())
}

fn verify_archive(path: &Path, expected_bytes: u64, expected_sha256: &str) -> Result<()> {
    let actual_bytes = fs::metadata(path)
        .with_context(|| format!("cannot inspect downloaded model {}", path.display()))?
        .len();
    if actual_bytes != expected_bytes {
        bail!("model archive size mismatch: expected {expected_bytes} bytes, got {actual_bytes}");
    }

    let file = File::open(path)
        .with_context(|| format!("cannot open downloaded model {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .with_context(|| format!("cannot hash downloaded model {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut actual_sha256 = String::with_capacity(64);
    for byte in digest {
        write!(&mut actual_sha256, "{byte:02x}")
            .expect("writing hexadecimal bytes to a String cannot fail");
    }
    if actual_sha256 != expected_sha256 {
        bail!("model archive SHA-256 mismatch: expected {expected_sha256}, got {actual_sha256}");
    }
    Ok(())
}

fn unpack_model_archive(archive_path: &Path, staging_dir: &Path) -> Result<()> {
    fs::create_dir(staging_dir)
        .with_context(|| format!("cannot create staging directory {}", staging_dir.display()))?;
    let archive = File::open(archive_path)
        .with_context(|| format!("cannot open model archive {}", archive_path.display()))?;
    let gz = flate2::read::GzDecoder::new(archive);
    tar::Archive::new(gz)
        .unpack(staging_dir)
        .context("failed to unpack model archive")?;
    flatten_single_subdir(staging_dir)?;
    if !is_installed(staging_dir) {
        bail!(
            "model archive did not contain the expected files in {}",
            staging_dir.display()
        );
    }
    Ok(())
}

fn promote_staged_model(staging_dir: &Path, model_dir: &Path, backup_dir: &Path) -> Result<()> {
    let moved_invalid_model = if model_dir.exists() {
        fs::rename(model_dir, backup_dir).with_context(|| {
            format!(
                "cannot preserve incomplete model {} as {}",
                model_dir.display(),
                backup_dir.display()
            )
        })?;
        warn!(from = %model_dir.display(), to = %backup_dir.display(), "preserved incomplete model directory");
        true
    } else {
        false
    };

    if let Err(error) = fs::rename(staging_dir, model_dir) {
        if moved_invalid_model {
            let _ = fs::rename(backup_dir, model_dir);
        }
        return Err(error).with_context(|| {
            format!(
                "cannot atomically install model into {}",
                model_dir.display()
            )
        });
    }
    Ok(())
}

/// Whisper large-v3-turbo q5_0 GGML model, used by the GPU engine (bench e17/e19).
#[cfg(any(feature = "whisper-gpu", feature = "whisper-vulkan"))]
const WHISPER_MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";
#[cfg(any(feature = "whisper-gpu", feature = "whisper-vulkan"))]
const WHISPER_MODEL_FILE: &str = "ggml-large-v3-turbo-q5_0.bin";

/// Return the local whisper model path, downloading it on first run.
#[cfg(any(feature = "whisper-gpu", feature = "whisper-vulkan"))]
pub fn ensure_whisper_model() -> Result<PathBuf> {
    let models_dir = data_dir()?.join("models");
    let model_path = models_dir.join(WHISPER_MODEL_FILE);
    if model_path.exists() {
        return Ok(model_path);
    }

    info!(
        url = WHISPER_MODEL_URL,
        "whisper model not found locally, downloading (~550 MB)"
    );
    fs::create_dir_all(&models_dir)
        .with_context(|| format!("cannot create {}", models_dir.display()))?;

    // Download to a .part file so a killed download never looks installed.
    let part_path = models_dir.join(format!("{WHISPER_MODEL_FILE}.part"));
    let response = ureq::get(WHISPER_MODEL_URL)
        .call()
        .with_context(|| format!("download failed: {WHISPER_MODEL_URL}"))?;
    let mut file = fs::File::create(&part_path)
        .with_context(|| format!("cannot create {}", part_path.display()))?;
    std::io::copy(&mut response.into_reader(), &mut file)
        .context("whisper model download interrupted")?;
    fs::rename(&part_path, &model_path)?;

    info!(path = %model_path.display(), "whisper model installed");
    Ok(model_path)
}

/// True if the model files are already present locally (no download
/// needed). Used by the settings window's status footer.
#[cfg(feature = "ui")]
pub fn model_installed() -> bool {
    data_dir().is_ok_and(|d| is_installed(&d.join("models").join(MODEL_DIR_NAME)))
}

fn is_installed(dir: &Path) -> bool {
    REQUIRED_FILES.iter().all(|file| {
        fs::metadata(dir.join(file)).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
    })
}

fn flatten_single_subdir(dir: &Path) -> Result<()> {
    let entries: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    if entries.len() == 1 && entries[0].path().is_dir() {
        let sub = entries[0].path();
        for entry in fs::read_dir(&sub)? {
            let entry = entry?;
            fs::rename(entry.path(), dir.join(entry.file_name()))?;
        }
        fs::remove_dir(sub)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("test clock must be after Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "grunt-bone-models-{label}-{}-{stamp}",
            std::process::id()
        ))
    }

    #[test]
    fn archive_verification_checks_size_and_sha256() {
        let root = test_dir("checksum");
        fs::create_dir(&root).expect("create checksum fixture directory");
        let archive = root.join("model.tar.gz.part");
        fs::write(&archive, b"verified model archive").expect("write checksum fixture");

        verify_archive(
            &archive,
            22,
            "69ccd5d69163ab7c07419ff2b4f4f2503a0c72881c7059563f27e37644df7c90",
        )
        .expect("matching archive should pass");
        assert!(verify_archive(&archive, 21, "unused").is_err());
        assert!(verify_archive(&archive, 22, &"0".repeat(64)).is_err());

        fs::remove_dir_all(root).expect("remove checksum fixture directory");
    }

    #[test]
    fn archive_is_unpacked_and_single_wrapper_directory_is_flattened() {
        let root = test_dir("unpack");
        fs::create_dir(&root).expect("create unpack fixture directory");
        let archive_path = root.join("model.tar.gz.part");
        let staging_dir = root.join("model.installing");
        let archive_file = File::create(&archive_path).expect("create archive fixture");
        let encoder = flate2::write::GzEncoder::new(archive_file, flate2::Compression::fast());
        let mut archive = tar::Builder::new(encoder);
        for required in REQUIRED_FILES {
            let contents = b"model fixture";
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            archive
                .append_data(&mut header, format!("wrapped/{required}"), &contents[..])
                .expect("append required model fixture");
        }
        let encoder = archive.into_inner().expect("finish tar fixture");
        encoder.finish().expect("finish gzip fixture");

        unpack_model_archive(&archive_path, &staging_dir)
            .expect("unpack and validate fixture archive");

        assert!(is_installed(&staging_dir));
        assert!(!staging_dir.join("wrapped").exists());
        fs::remove_dir_all(root).expect("remove unpack fixture directory");
    }

    #[test]
    fn promotion_preserves_incomplete_model_and_installs_staging() {
        let root = test_dir("promotion");
        let model_dir = root.join(MODEL_DIR_NAME);
        let staging_dir = root.join("model.installing");
        let backup_dir = root.join("model.invalid");
        fs::create_dir_all(&model_dir).expect("create incomplete model fixture");
        fs::write(model_dir.join("partial"), b"old").expect("write incomplete model fixture");
        fs::create_dir(&staging_dir).expect("create staging fixture");
        for required in REQUIRED_FILES {
            fs::write(staging_dir.join(required), b"new").expect("write required model fixture");
        }

        promote_staged_model(&staging_dir, &model_dir, &backup_dir)
            .expect("promote complete staging model");

        assert!(is_installed(&model_dir));
        assert_eq!(
            fs::read(backup_dir.join("partial")).expect("read preserved incomplete model"),
            b"old"
        );
        assert!(!staging_dir.exists());

        fs::remove_dir_all(root).expect("remove promotion fixture directory");
    }

    #[test]
    fn zero_length_required_file_is_not_an_installed_model() {
        let root = test_dir("zero-length");
        fs::create_dir(&root).expect("create zero-length fixture directory");
        for required in REQUIRED_FILES {
            fs::write(root.join(required), b"model fixture").expect("write required model fixture");
        }
        fs::write(root.join(REQUIRED_FILES[0]), b"").expect("truncate required model fixture");

        assert!(!is_installed(&root));

        fs::remove_dir_all(root).expect("remove zero-length fixture directory");
    }
}
