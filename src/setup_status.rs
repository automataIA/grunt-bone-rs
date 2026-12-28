//! Read-only view of the model installation, for the settings window.
//!
//! The download runs in the daemon (`models::ensure_model`), so all this can
//! do is watch the files it leaves in the models directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::models;

/// Mirrors of the private names and size in `models.rs`.
const MODEL_DIR_NAME: &str = "parakeet-tdt-0.6b-v3-int8";
const MODEL_ARCHIVE_BYTES: u64 = 478_517_071;

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const STALL_AFTER: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelState {
    Ready,
    Missing,
    Downloading { done_mb: u64, total_mb: u64 },
    Preparing,
    Stalled,
}

/// The archive being followed between polls.
struct Download {
    path: PathBuf,
    len: u64,
    /// `None`: found already old and never seen growing.
    active_at: Option<Instant>,
}

#[derive(Default)]
pub struct ModelWatch {
    last: Option<(Instant, ModelState)>,
    download: Option<Download>,
}

impl ModelWatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Current state; the disk is read at most once every 500 ms.
    pub fn poll(&mut self, now: Instant) -> ModelState {
        if let Some(state) = self.cached(now) {
            return state;
        }
        match models::data_dir() {
            Ok(dir) => self.poll_dir(&dir.join("models"), models::model_installed(), now),
            Err(_) => ModelState::Missing,
        }
    }

    fn cached(&self, now: Instant) -> Option<ModelState> {
        self.last
            .filter(|&(at, _)| now.saturating_duration_since(at) < POLL_INTERVAL)
            .map(|(_, state)| state)
    }

    fn poll_dir(&mut self, models_dir: &Path, installed: bool, now: Instant) -> ModelState {
        if let Some(state) = self.cached(now) {
            return state;
        }
        let state = if installed {
            ModelState::Ready
        } else {
            self.observe(models_dir, now)
        };
        self.last = Some((now, state));
        state
    }

    fn observe(&mut self, models_dir: &Path, now: Instant) -> ModelState {
        let prefix = format!("{MODEL_DIR_NAME}.");
        let mut newest: Option<(SystemTime, PathBuf, u64)> = None;
        let mut installing = false;
        for entry in fs::read_dir(models_dir).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(&prefix)) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if rest.ends_with(".installing") && meta.is_dir() {
                installing = true;
            } else if rest.ends_with(".tar.gz.part") && meta.is_file() {
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if newest.as_ref().is_none_or(|(at, ..)| modified > *at) {
                    newest = Some((modified, entry.path(), meta.len()));
                }
            }
        }

        // An incomplete archive wins over a staging directory: unpacking
        // only starts from a complete one, so that directory is a leftover.
        match newest {
            Some((modified, path, len)) if len < MODEL_ARCHIVE_BYTES => {
                self.follow(path, len, modified, now)
            }
            newest => {
                self.download = None;
                if installing || newest.is_some() {
                    ModelState::Preparing
                } else {
                    ModelState::Missing
                }
            }
        }
    }

    fn follow(
        &mut self,
        path: PathBuf,
        len: u64,
        modified: SystemTime,
        now: Instant,
    ) -> ModelState {
        let active_at = match &self.download {
            // A shorter file is a retry that just truncated it: also alive.
            Some(d) if d.path == path => {
                if d.len == len {
                    d.active_at
                } else {
                    Some(now)
                }
            }
            _ => {
                let age = modified.elapsed().unwrap_or_default();
                (age < STALL_AFTER).then(|| now.checked_sub(age).unwrap_or(now))
            }
        };
        self.download = Some(Download {
            path,
            len,
            active_at,
        });
        if active_at.is_some_and(|at| now.saturating_duration_since(at) < STALL_AFTER) {
            ModelState::Downloading {
                done_mb: len / 1_000_000,
                total_mb: MODEL_ARCHIVE_BYTES / 1_000_000,
            }
        } else {
            ModelState::Stalled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("grunt-bone-setup-{label}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        /// A sparse archive of `len` bytes, last written `age` seconds ago.
        fn part(&self, suffix: &str, len: u64, age: u64) {
            let path = self
                .0
                .join(format!("{MODEL_DIR_NAME}.{suffix}.tar.gz.part"));
            let file = File::create(path).unwrap();
            file.set_len(len).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
        }

        fn installing(&self, suffix: &str) {
            fs::create_dir(self.0.join(format!("{MODEL_DIR_NAME}.{suffix}.installing"))).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn downloading(done_mb: u64) -> ModelState {
        ModelState::Downloading {
            done_mb,
            total_mb: 478,
        }
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn ready_and_missing() {
        let dir = TempDir::new("missing");
        let now = Instant::now();
        assert_eq!(
            ModelWatch::new().poll_dir(&dir.0, true, now),
            ModelState::Ready
        );
        assert_eq!(
            ModelWatch::new().poll_dir(&dir.0, false, now),
            ModelState::Missing
        );
        assert_eq!(
            ModelWatch::new().poll_dir(&dir.0.join("absent"), false, now),
            ModelState::Missing
        );
    }

    #[test]
    fn a_growing_archive_stalls_after_30_s_and_resumes() {
        let dir = TempDir::new("stall");
        let mut watch = ModelWatch::new();
        let start = Instant::now();
        dir.part("1", 10_000_000, 0);
        assert_eq!(watch.poll_dir(&dir.0, false, start), downloading(10));
        dir.part("1", 20_000_000, 0);
        let grew = start + secs(20);
        assert_eq!(watch.poll_dir(&dir.0, false, grew), downloading(20));
        assert_eq!(
            watch.poll_dir(&dir.0, false, grew + secs(29)),
            downloading(20)
        );
        assert_eq!(
            watch.poll_dir(&dir.0, false, grew + secs(30)),
            ModelState::Stalled
        );
        dir.part("1", 30_000_000, 0);
        assert_eq!(
            watch.poll_dir(&dir.0, false, grew + secs(40)),
            downloading(30)
        );
    }

    #[test]
    fn an_old_leftover_is_stalled_until_it_grows() {
        let dir = TempDir::new("leftover");
        let mut watch = ModelWatch::new();
        let now = Instant::now();
        dir.part("1", 10_000_000, 3600);
        assert_eq!(watch.poll_dir(&dir.0, false, now), ModelState::Stalled);
        dir.part("1", 11_000_000, 0);
        assert_eq!(
            watch.poll_dir(&dir.0, false, now + secs(1)),
            downloading(11)
        );
    }

    #[test]
    fn the_most_recently_modified_archive_counts() {
        let dir = TempDir::new("newest");
        dir.part("1", 400_000_000, 3600);
        dir.part("2", 5_000_000, 1);
        dir.installing("1");
        assert_eq!(
            ModelWatch::new().poll_dir(&dir.0, false, Instant::now()),
            downloading(5)
        );
    }

    #[test]
    fn verifying_and_unpacking_are_preparing() {
        let verifying = TempDir::new("verifying");
        verifying.part("1", MODEL_ARCHIVE_BYTES, 60);
        let unpacking = TempDir::new("unpacking");
        unpacking.installing("1");
        for dir in [&verifying, &unpacking] {
            assert_eq!(
                ModelWatch::new().poll_dir(&dir.0, false, Instant::now()),
                ModelState::Preparing
            );
        }
    }

    #[test]
    fn whisper_downloads_do_not_count() {
        let dir = TempDir::new("whisper");
        fs::write(dir.0.join("ggml-large-v3-turbo-q5_0.bin.part"), b"x").unwrap();
        assert_eq!(
            ModelWatch::new().poll_dir(&dir.0, false, Instant::now()),
            ModelState::Missing
        );
    }

    #[test]
    fn the_disk_is_read_at_most_every_500_ms() {
        let dir = TempDir::new("throttle");
        let mut watch = ModelWatch::new();
        let now = Instant::now();
        assert_eq!(watch.poll_dir(&dir.0, false, now), ModelState::Missing);
        dir.installing("1");
        let early = now + Duration::from_millis(499);
        assert_eq!(watch.poll_dir(&dir.0, false, early), ModelState::Missing);
        assert_eq!(watch.poll(early), ModelState::Missing);
        let later = now + POLL_INTERVAL;
        assert_eq!(watch.poll_dir(&dir.0, false, later), ModelState::Preparing);
    }
}
