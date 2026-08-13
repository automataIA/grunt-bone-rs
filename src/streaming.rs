//! Where a long dictation can be cut and transcribed while it is still
//! being recorded.
//!
//! Transcription only starts at stop today, so a two-minute take pays its
//! whole inference after the second keypress. Cutting the audio at a
//! silence gap lets the worker transcribe the finished part in the
//! meantime; only the tail is left when the take ends.
//!
//! The cut is always inside a silence long enough that no word can be
//! split by it — that is the only thing keeping the joined transcript
//! equal to the one-pass one.

/// 20 ms at 16 kHz, as in [`crate::audio::trim_silence`].
const FRAME: usize = 320;
/// Same gate as the silence trim: below this a frame is silence.
const RMS_THRESHOLD: f32 = 0.003;
/// Only a pause at least this long may be cut.
const SILENCE_FRAMES: usize = 25; // 500 ms
/// Never commit less than this much audio: short segments lose the
/// context the model needs for punctuation.
const MIN_SEGMENT: usize = 24_000; // 1.5 s at 16 kHz

/// Index in `samples`, at or after `from`, where the recording can be cut.
///
/// `None` when nothing is safe to commit yet: too little pending audio, or
/// no long enough pause in it.
pub fn next_cut(samples: &[f32], from: usize) -> Option<usize> {
    let region = samples.get(from..)?;
    if region.len() < MIN_SEGMENT {
        return None;
    }
    let silent: Vec<bool> = region
        .chunks(FRAME)
        .map(|frame| rms(frame) <= RMS_THRESHOLD)
        .collect();

    // The last pause that leaves at least MIN_SEGMENT behind it. Cutting
    // in its middle keeps silence on both sides of the split, so each
    // half still looks like an ordinary recording to the model.
    let mut end = silent.len();
    while end > 0 {
        if !silent[end - 1] {
            end -= 1;
            continue;
        }
        let mut start = end;
        while start > 0 && silent[start - 1] {
            start -= 1;
        }
        if end - start >= SILENCE_FRAMES {
            let cut = (start + end) / 2 * FRAME;
            // Nothing but silence before the pause: there is no transcript
            // to gain, only an inference to pay for.
            if cut >= MIN_SEGMENT && silent[..start].iter().any(|&s| !s) {
                return Some(from + cut);
            }
            // Earlier pauses are shorter still: nothing to commit.
            return None;
        }
        end = start;
    }
    None
}

fn rms(frame: &[f32]) -> f32 {
    if frame.is_empty() {
        return 0.0;
    }
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt()
}

/// Glue a committed prefix and the tail of the take into one transcript.
pub fn join(prefix: &str, tail: &str) -> String {
    match (prefix.trim(), tail.trim()) {
        ("", tail) => tail.to_string(),
        (prefix, "") => prefix.to_string(),
        (prefix, tail) => format!("{prefix} {tail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `speech` and `silence` in 20 ms frames.
    fn take(parts: &[(&str, usize)]) -> Vec<f32> {
        parts
            .iter()
            .flat_map(|(kind, frames)| {
                let level = if *kind == "speech" { 0.2 } else { 0.0 };
                std::iter::repeat_n(level, frames * FRAME)
            })
            .collect()
    }

    #[test]
    fn a_long_pause_after_enough_speech_is_a_cut() {
        // 2 s speech, 600 ms pause, 1 s speech.
        let samples = take(&[("speech", 100), ("silence", 30), ("speech", 50)]);
        let cut = next_cut(&samples, 0).expect("cut inside the pause");
        assert!(
            cut > 100 * FRAME && cut < 130 * FRAME,
            "cut at {cut} is outside the pause"
        );
    }

    #[test]
    fn a_short_pause_is_never_cut() {
        // 300 ms pause: shorter than SILENCE_FRAMES, a word may straddle it.
        let samples = take(&[("speech", 100), ("silence", 15), ("speech", 50)]);
        assert_eq!(next_cut(&samples, 0), None);
    }

    #[test]
    fn too_little_speech_before_the_pause_waits() {
        // 1 s only: committing it would cost the model its context.
        let samples = take(&[("speech", 50), ("silence", 40)]);
        assert_eq!(next_cut(&samples, 0), None);
    }

    #[test]
    fn only_audio_past_the_committed_offset_counts() {
        let samples = take(&[("speech", 100), ("silence", 30), ("speech", 50)]);
        let first = next_cut(&samples, 0).unwrap();
        // Everything after the cut is one short burst: nothing more to commit.
        assert_eq!(next_cut(&samples, first), None);
    }

    #[test]
    fn the_latest_pause_wins() {
        let samples = take(&[
            ("speech", 100),
            ("silence", 30),
            ("speech", 100),
            ("silence", 30),
            ("speech", 50),
        ]);
        let cut = next_cut(&samples, 0).unwrap();
        assert!(cut > 230 * FRAME, "expected the second pause, got {cut}");
    }

    #[test]
    fn silence_only_and_empty_takes_are_safe() {
        // 4 s of nothing: a cut here would transcribe silence.
        assert_eq!(next_cut(&take(&[("silence", 200)]), 0), None);
        assert_eq!(next_cut(&[], 0), None);
        assert_eq!(next_cut(&[0.0; 10], 999), None);
    }

    #[test]
    fn joining_keeps_one_space_and_survives_empty_halves() {
        assert_eq!(
            join("Hello there.", "How are you?"),
            "Hello there. How are you?"
        );
        assert_eq!(join("", "Only the tail."), "Only the tail.");
        assert_eq!(join("Only the prefix.", "  "), "Only the prefix.");
        assert_eq!(join("", ""), "");
    }
}
