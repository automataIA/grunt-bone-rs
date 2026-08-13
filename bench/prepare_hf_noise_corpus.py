#!/usr/bin/env python3
"""Prepare a deterministic, locally ignored FLEURS + MUSAN support corpus."""

from __future__ import annotations

import argparse
import io
import math
import shutil
import sys
import tarfile
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import soundfile as sf

FLEURS_REVISION = "70bb2e84b976b7e960aa89f1c648e09c59f894dd"
MUSAN_REVISION = "76f9882cfa4475efe11508ac9aa32722f84ca5b7"
SAMPLE_RATE = 16_000
SNR_BY_CONDITION = {"noise-low": 20.0, "noise-medium": 10.0, "noise-high": 5.0}
MANIFEST_HEADER = (
    "sample_id\tcorpus\tscenario\tsession\tdevice\tspeaker\t"
    "sample_rate_hz\tduration_secs\twav\treference\n"
)


@dataclass
class CleanSample:
    source_id: str
    split: str
    transcription: str
    gender: str
    speaker_id: str
    samples: np.ndarray


@dataclass
class NoiseSample:
    source_path: str
    samples: np.ndarray
    stationarity_cv: float
    spectral_flatness: float

    @property
    def score(self) -> float:
        return self.spectral_flatness - self.stationarity_cv


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--dev-count", type=int, default=10)
    parser.add_argument("--test-count", type=int, default=5)
    parser.add_argument("--noise-scan", type=int, default=120)
    parser.add_argument("--seed", type=int, default=20260804)
    parser.add_argument("--base-manifest", type=Path)
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args()


def mono_f32(audio: object) -> tuple[np.ndarray, int]:
    if not isinstance(audio, dict):
        raise TypeError("unexpected Hugging Face audio value")
    payload = audio.get("bytes")
    path = audio.get("path")
    source = io.BytesIO(payload) if payload is not None else path
    if source is None:
        raise ValueError("Hugging Face audio has neither bytes nor path")
    samples, rate = sf.read(source, dtype="float32", always_2d=True)
    return samples.mean(axis=1, dtype=np.float32), int(rate)


def active_rms(samples: np.ndarray) -> float:
    frame_length = 320
    usable = len(samples) - len(samples) % frame_length
    if usable < frame_length:
        return float(np.sqrt(np.mean(np.square(samples, dtype=np.float64))))
    frames = samples[:usable].reshape(-1, frame_length)
    frame_rms = np.sqrt(np.mean(np.square(frames, dtype=np.float64), axis=1))
    active = frame_rms[frame_rms >= np.quantile(frame_rms, 0.35)]
    return float(np.sqrt(np.mean(np.square(active, dtype=np.float64))))


def analyze_noise(samples: np.ndarray) -> tuple[float, float]:
    samples = samples - np.mean(samples, dtype=np.float64)
    frame_length = 320
    usable = len(samples) - len(samples) % frame_length
    if usable < SAMPLE_RATE * 3:
        return math.inf, 0.0
    frames = samples[:usable].reshape(-1, frame_length)
    rms = np.sqrt(np.mean(np.square(frames, dtype=np.float64), axis=1))
    mean_rms = float(np.mean(rms))
    if mean_rms < 1e-5:
        return math.inf, 0.0
    stationarity_cv = float(np.std(rms) / mean_rms)
    spectrum = np.square(np.abs(np.fft.rfft(frames, axis=1)), dtype=np.float64)
    spectrum = spectrum[:, 1:] + 1e-12
    flatness = np.exp(np.mean(np.log(spectrum), axis=1)) / np.mean(spectrum, axis=1)
    return stationarity_cv, float(np.median(flatness))


def noise_segment(samples: np.ndarray, length: int, offset: int) -> np.ndarray:
    if len(samples) == 0:
        raise ValueError("empty noise sample")
    repeats = math.ceil((length + offset) / len(samples))
    tiled = np.tile(samples, repeats)
    return tiled[offset : offset + length].astype(np.float32, copy=True)


def mix_at_snr(clean: np.ndarray, noise: np.ndarray, snr_db: float) -> np.ndarray:
    clean_level = active_rms(clean)
    noise = noise - np.mean(noise, dtype=np.float64)
    noise_level = float(np.sqrt(np.mean(np.square(noise, dtype=np.float64))))
    if clean_level <= 1e-7 or noise_level <= 1e-7:
        raise ValueError("clean speech or noise has insufficient level")
    target_noise_level = clean_level / (10.0 ** (snr_db / 20.0))
    mixed = clean.astype(np.float64) + noise.astype(np.float64) * (
        target_noise_level / noise_level
    )
    peak = float(np.max(np.abs(mixed)))
    if peak > 0.98:
        mixed *= 0.98 / peak
    return mixed.astype(np.float32)


def collect_clean(split: str, count: int) -> list[CleanSample]:
    if split != "validation":
        raise ValueError(f"unsupported local FLEURS split: {split}")
    from huggingface_hub import hf_hub_download

    tsv_path = hf_hub_download(
        "google/fleurs",
        "data/it_it/dev.tsv",
        repo_type="dataset",
        revision=FLEURS_REVISION,
    )
    archive_path = hf_hub_download(
        "google/fleurs",
        "data/it_it/audio/dev.tar.gz",
        repo_type="dataset",
        revision=FLEURS_REVISION,
    )
    rows: list[list[str]] = []
    seen_speakers: set[str] = set()
    with Path(tsv_path).open(encoding="utf-8") as handle:
        for line in handle:
            fields = line.rstrip("\n").split("\t")
            if len(fields) < 7 or fields[0] in seen_speakers:
                continue
            seen_speakers.add(fields[0])
            rows.append(fields)
            if len(rows) == count:
                break
    if len(rows) < count:
        raise RuntimeError(
            f"FLEURS {split} yielded {len(rows)} unique speakers, need {count}"
        )

    selected: list[CleanSample] = []
    with tarfile.open(archive_path, "r:gz") as archive:
        members = {
            Path(member.name).name: member
            for member in archive.getmembers()
            if member.isfile()
        }
        for fields in rows:
            (
                speaker_id,
                filename,
                _raw,
                transcription,
                _phones,
                _sample_count,
                gender,
            ) = fields[:7]
            member = members.get(filename)
            if member is None:
                raise RuntimeError(f"FLEURS archive is missing {filename}")
            extracted = archive.extractfile(member)
            if extracted is None:
                raise RuntimeError(f"cannot read FLEURS archive member {filename}")
            samples, rate = sf.read(
                io.BytesIO(extracted.read()), dtype="float32", always_2d=True
            )
            mono = samples.mean(axis=1, dtype=np.float32)
            if rate != SAMPLE_RATE or len(mono) < SAMPLE_RATE * 2:
                raise RuntimeError(f"unexpected FLEURS audio format for {filename}")
            selected.append(
                CleanSample(
                    source_id=Path(filename).stem,
                    split=split,
                    transcription=transcription.strip(),
                    gender=gender.lower(),
                    speaker_id=speaker_id,
                    samples=mono,
                )
            )
    return selected


def collect_noises(scan: int, needed: int) -> list[NoiseSample]:
    from datasets import Audio, load_dataset
    from huggingface_hub import hf_hub_download

    parquet_path = hf_hub_download(
        "corypaik/musan",
        "noise/train-00000-of-00002.parquet",
        repo_type="dataset",
        revision=MUSAN_REVISION,
    )
    candidates: list[NoiseSample] = []
    free_sound_seen = 0
    stream = load_dataset("parquet", data_files=parquet_path, split="train")
    stream = stream.cast_column("audio", Audio(decode=False))
    for row in stream:
        if row.get("source") != "free-sound":
            continue
        free_sound_seen += 1
        samples, rate = mono_f32(row["audio"])
        if rate != SAMPLE_RATE or len(samples) < SAMPLE_RATE * 3:
            continue
        stationarity_cv, spectral_flatness = analyze_noise(samples)
        if math.isfinite(stationarity_cv):
            candidates.append(
                NoiseSample(
                    source_path=str(row.get("path", f"free-sound-{free_sound_seen}")),
                    samples=samples,
                    stationarity_cv=stationarity_cv,
                    spectral_flatness=spectral_flatness,
                )
            )
        if free_sound_seen >= scan:
            break
    candidates.sort(key=lambda item: (-item.score, item.source_path))
    if len(candidates) < needed:
        raise RuntimeError(
            f"MUSAN yielded {len(candidates)} usable noises, need {needed}"
        )
    return candidates[:needed]


def safe_id(value: str) -> str:
    return "".join(character if character.isalnum() else "-" for character in value)


def write_wav(path: Path, samples: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    sf.write(path, samples, SAMPLE_RATE, subtype="PCM_16", format="WAV")


def relative_to_repo(path: Path, repo_root: Path) -> str:
    try:
        return str(path.resolve().relative_to(repo_root.resolve()))
    except ValueError:
        return str(path.resolve())


def prepare(args: argparse.Namespace) -> None:
    if args.dev_count < 1 or args.test_count < 1 or args.noise_scan < 1:
        raise ValueError("counts and --noise-scan must be positive")
    if args.output.exists():
        raise FileExistsError(f"refusing to overwrite existing output: {args.output}")

    repo_root = Path(__file__).resolve().parent.parent
    base_manifest = args.base_manifest or repo_root / "bench/mic-corpus.tsv"
    base_text = base_manifest.read_text(encoding="utf-8")
    if not base_text.startswith(MANIFEST_HEADER):
        raise ValueError(f"invalid base manifest header: {base_manifest}")

    output = args.output.resolve()
    output.mkdir(parents=True)
    try:
        clean_samples = collect_clean("validation", args.dev_count + args.test_count)
        for index, clean in enumerate(clean_samples):
            clean.split = "dev" if index < args.dev_count else "holdout"
        noises = collect_noises(args.noise_scan, len(clean_samples))
        rng = np.random.default_rng(args.seed)

        support_rows: list[str] = []
        provenance_rows: list[str] = []
        for index, (clean, noise) in enumerate(
            zip(clean_samples, noises, strict=True), 1
        ):
            source_id = safe_id(clean.source_id)
            pair_id = f"hf-{clean.split}-{source_id}"
            conditions: dict[str, np.ndarray] = {"quiet": clean.samples}
            offset = int(rng.integers(0, max(1, len(noise.samples))))
            segment = noise_segment(noise.samples, len(clean.samples), offset)
            for condition, snr in SNR_BY_CONDITION.items():
                conditions[condition] = mix_at_snr(clean.samples, segment, snr)

            for condition, samples in conditions.items():
                sample_id = f"{pair_id}-{condition}"
                manifest_scenario = f"hf-{clean.split}-{condition}"
                wav = output / "raw" / condition / f"{sample_id}.wav"
                reference = wav.with_suffix(".txt")
                write_wav(wav, samples)
                reference.write_text(clean.transcription + "\n", encoding="utf-8")
                duration = len(samples) / SAMPLE_RATE
                wav_path = relative_to_repo(wav, repo_root)
                reference_path = relative_to_repo(reference, repo_root)
                support_rows.append(
                    f"{sample_id}\tsupport-hf\t{manifest_scenario}\tfleurs-{clean.split}\t"
                    f"fleurs-original-recording\tfleurs-speaker-{clean.speaker_id}\t"
                    f"16000\t{duration:.4f}\t{wav_path}\t{reference_path}\n"
                )
                snr = (
                    "clean"
                    if condition == "quiet"
                    else str(SNR_BY_CONDITION[condition])
                )
                provenance_rows.append(
                    f"{sample_id}\t{pair_id}\tvalidation\t{clean.split}\t{clean.source_id}\t{clean.speaker_id}\t{clean.gender}\t"
                    f"{condition}\t{snr}\t{noise.source_path}\t{noise.stationarity_cv:.6f}\t"
                    f"{noise.spectral_flatness:.6f}\t{args.seed}\n"
                )

        (output / "support-manifest.tsv").write_text(
            MANIFEST_HEADER + "".join(support_rows), encoding="utf-8"
        )
        (output / "manifest.tsv").write_text(
            base_text.rstrip("\n") + "\n" + "".join(support_rows), encoding="utf-8"
        )
        (output / "provenance.tsv").write_text(
            "sample_id\tpair_id\tfleurs_split\tselection_role\tfleurs_id\tfleurs_speaker\tgender\tcondition\t"
            "snr_db\tmusan_noise_path\tnoise_stationarity_cv\t"
            "noise_spectral_flatness\tseed\n" + "".join(provenance_rows),
            encoding="utf-8",
        )
        (output / "ATTRIBUTION.md").write_text(
            "# Dataset attribution\n\n"
            f"- Google FLEURS `it_it`, revision `{FLEURS_REVISION}`, CC BY 4.0.\n"
            "  Fifteen rows come from the official `validation` split; the first ten are\n"
            "  labelled local `dev` and the final five remain a local holdout.\n"
            f"- MUSAN `noise`, revision `{MUSAN_REVISION}`, using only the `free-sound` "
            "source whose bundled license map states that selected recordings are public domain.\n"
            "- Generated mixtures are local benchmark material and are not shipped with the app.\n",
            encoding="utf-8",
        )
        print(
            f"Prepared {len(clean_samples)} clean/noise pairs ({len(support_rows)} WAVs) in {output}"
        )
        print(f"Combined manifest: {output / 'manifest.tsv'}")
    except BaseException:
        shutil.rmtree(output)
        raise


def self_test() -> None:
    time = np.arange(SAMPLE_RATE * 4, dtype=np.float32) / SAMPLE_RATE
    clean = (0.2 * np.sin(2 * np.pi * 220 * time)).astype(np.float32)
    rng = np.random.default_rng(7)
    noise = rng.normal(0.0, 0.1, len(clean)).astype(np.float32)
    mixed = mix_at_snr(clean, noise, 10.0)
    if len(mixed) != len(clean) or not np.all(np.isfinite(mixed)):
        raise AssertionError("mix invariant failed")
    if float(np.max(np.abs(mixed))) > 0.980001:
        raise AssertionError("anti-clipping invariant failed")
    stationary_cv, flatness = analyze_noise(noise)
    if not (stationary_cv < 0.2 and flatness > 0.4):
        raise AssertionError("stationary white-noise analysis failed")
    print("self-test passed")


def main() -> int:
    args = parse_args()
    try:
        if args.self_test:
            self_test()
        else:
            prepare(args)
    except (OSError, RuntimeError, TypeError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
