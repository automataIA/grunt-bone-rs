# STT autoresearch loop

Adaptation of `info/autoresearch/program.md` to this project: instead of
training an LLM, each experiment tweaks the STT pipeline (or build flags)
and is scored by the benchmark.

## Metric

`cargo run --release -- bench` prints a machine-readable line:

```
BENCH mean_wer=0.0789 micro_wer=0.0650 mean_rtf=0.0422 preprocess_rtf=0.000010 clipping=0.0000 load_secs=3.15 first_infer_secs=0.10
```

Ranking rule (in priority order):

1. `mean_wer` lower is better (accuracy on 15 real samples, 5 languages).
2. `mean_rtf` lower is better (speed; must stay well below 1.0).
3. `first_infer_secs` lower is better (first-dictation latency UX).

`micro_wer` weights every reference word equally, while `mean_wer` keeps the
historical per-sample macro average. `preprocess_rtf` isolates front-end cost;
`clipping` is the mean ratio of input samples at or above ±0.999.

A change is **kept** if it improves a higher-priority metric without
regressing the ones above it by more than noise (~±0.002 wer, ~±0.005 rtf
between runs). Simplicity criterion from the original program applies:
equal metrics + less code = keep.

## Samples

`bench/samples/` — 15 WAVs (en/it/fr/de/es × 3) from LibriSpeech and
Multilingual LibriSpeech (CC-BY-4.0) with reference transcripts, fetched
by `bench/prepare_samples.sh` (requires curl, jq, ffmpeg). Note: MLS
references use historic book spellings, which inflates absolute WER —
only relative comparisons matter here.

The runner scans recursively. WAVs directly in `bench/samples/` are reported
as scenario `default`; use sibling WAV/TXT pairs in subdirectories such as
`mic/quiet`, `mic/fan`, `mic/keyboard`, and `synthetic/snr_10`. Keep the clean
scenario as a regression guardrail and compare filters on identical source WAVs.

## The loop

LOOP:

1. Pick an experiment idea (pipeline, build flags, model options).
2. Apply it to the source.
3. `cargo clippy -- -D warnings && cargo test` must stay green.
4. `cargo build --release && cargo run --release -- bench > bench/run.log`
5. Read the `BENCH` line; compare with the current best.
6. Log one row in `bench/results.tsv`.
7. Keep or revert the source change accordingly.

Deviation from the original program: no autonomous git commits (repo
policy — the user commits). Experiments are identified by an `id` column
instead of a commit hash; kept changes accumulate in the working tree.

## results.tsv columns

```
id	mean_wer	mean_rtf	load_secs	first_infer_secs	status	description
```

`status`: `keep`, `discard`, or `crash` (use 9.9999 for crashed metrics).
