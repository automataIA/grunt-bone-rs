#!/usr/bin/env python3
"""Generate a DPDFNet laboratory corpus from the microphone TSV manifest.

This script is intentionally not part of the application runtime. Run it with
the pinned laboratory virtual environment documented in plan-noise.md.
"""

from __future__ import annotations

import argparse
import csv
import shutil
import sys
import time
from pathlib import Path

import numpy as np
import soundfile as sf
from dpdfnet.api import _enhance_with_runtime
from dpdfnet.audio import pcm16_safe
from dpdfnet.onnx_backend import build_runtime_model

EXPECTED_COLUMNS = [
    "sample_id",
    "corpus",
    "scenario",
    "session",
    "device",
    "speaker",
    "sample_rate_hz",
    "duration_secs",
    "wav",
    "reference",
]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Generate an offline DPDFNet candidate without modifying raw audio."
    )
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--attn-limit-db", type=float)
    return parser.parse_args()


def resolve_repo_path(repo_root: Path, value: str) -> Path:
    path = Path(value)
    return path if path.is_absolute() else repo_root / path


def main() -> int:
    args = parse_args()
    repo_root = Path(__file__).resolve().parent.parent
    manifest = args.manifest.resolve()
    output = args.output.resolve()
    model = args.model.resolve()

    if output.exists():
        raise SystemExit(f"refusing to overwrite existing output: {output}")
    if not manifest.is_file():
        raise SystemExit(f"manifest not found: {manifest}")
    if not model.is_file():
        raise SystemExit(f"model not found: {model}")
    if args.attn_limit_db is not None and args.attn_limit_db < 0:
        raise SystemExit("--attn-limit-db must be non-negative")

    with manifest.open(newline="", encoding="utf-8") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        if reader.fieldnames != EXPECTED_COLUMNS:
            raise SystemExit(f"unexpected manifest columns: {reader.fieldnames}")
        rows = list(reader)
    if not rows:
        raise SystemExit("manifest contains no samples")

    load_started = time.perf_counter()
    runtime = build_runtime_model(model)
    load_seconds = time.perf_counter() - load_started

    # librosa/numba compile signal-processing kernels on first use. Keep that
    # one-time cost separate from steady-state preprocessing RTF.
    warmup_started = time.perf_counter()
    _enhance_with_runtime(
        np.zeros(16_000, dtype=np.float32),
        16_000,
        runtime=runtime,
        model_sample_rate=16_000,
        attn_limit_db=args.attn_limit_db,
    )
    warmup_seconds = time.perf_counter() - warmup_started
    corpus_dir = output / "corpus"
    corpus_dir.mkdir(parents=True)
    records: list[tuple[str, str, float, float, float]] = []

    for index, row in enumerate(rows, start=1):
        sample_id = row["sample_id"]
        scenario = row["scenario"]
        source_wav = resolve_repo_path(repo_root, row["wav"])
        source_txt = resolve_repo_path(repo_root, row["reference"])
        if not source_wav.is_file() or not source_txt.is_file():
            raise SystemExit(f"missing source pair for {sample_id}")
        if int(row["sample_rate_hz"]) != 16_000:
            raise SystemExit(f"unsupported sample rate for {sample_id}")

        audio, sample_rate = sf.read(source_wav, dtype="float32", always_2d=False)
        if sample_rate != 16_000 or audio.ndim != 1:
            raise SystemExit(f"expected mono 16 kHz WAV for {sample_id}")
        destination_dir = corpus_dir / scenario
        destination_dir.mkdir(exist_ok=True)
        destination_wav = destination_dir / f"{sample_id}.wav"
        destination_txt = destination_dir / f"{sample_id}.txt"

        started = time.perf_counter()
        enhanced = _enhance_with_runtime(
            audio,
            sample_rate,
            runtime=runtime,
            model_sample_rate=16_000,
            attn_limit_db=args.attn_limit_db,
        )
        elapsed = time.perf_counter() - started
        sf.write(destination_wav, pcm16_safe(enhanced), sample_rate, subtype="PCM_16")
        shutil.copy2(source_txt, destination_txt)

        duration = len(audio) / sample_rate
        rtf = elapsed / duration
        records.append((sample_id, scenario, duration, elapsed, rtf))
        print(f"[{index}/{len(rows)}] {sample_id}: RTF {rtf:.6f}", file=sys.stderr)

    total_audio = sum(record[2] for record in records)
    total_elapsed = sum(record[3] for record in records)
    with (output / "preprocess.tsv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(
            ["sample_id", "scenario", "audio_seconds", "elapsed_seconds", "rtf"]
        )
        for record in records:
            writer.writerow(
                [
                    record[0],
                    record[1],
                    f"{record[2]:.6f}",
                    f"{record[3]:.6f}",
                    f"{record[4]:.6f}",
                ]
            )
    with (output / "summary.tsv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(
            [
                "samples",
                "audio_seconds",
                "elapsed_seconds",
                "aggregate_rtf",
                "attn_limit_db",
                "model_load_seconds",
                "warmup_seconds",
            ]
        )
        writer.writerow(
            [
                len(records),
                f"{total_audio:.6f}",
                f"{total_elapsed:.6f}",
                f"{total_elapsed / total_audio:.6f}",
                "none" if args.attn_limit_db is None else f"{args.attn_limit_db:g}",
                f"{load_seconds:.6f}",
                f"{warmup_seconds:.6f}",
            ]
        )
    shutil.copy2(manifest, output / "manifest.tsv")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
