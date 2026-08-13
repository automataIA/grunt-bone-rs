# DPDFNet Step 4 offline protocol

This file freezes the reproducible Phase A laboratory spike. DPDFNet is not a
product dependency and none of the Python tooling below is required by users.

## Provenance

- Official code: <https://github.com/ceva-ip/DPDFNet>, commit
  `1333776d470f01ecf4a533f098f4e8aeb3d00b89` (package version `0.6.0`).
- Code license: Apache-2.0 (`LICENSE` in the pinned repository).
- Official model repository: <https://huggingface.co/Ceva-IP/DPDFNet>, revision
  `dd6818d00f50c836fed43a6243ebe49116de5964`.
- Baseline 16 kHz model: `onnx/baseline.onnx`, 8,722,707 bytes, SHA-256
  `371d26182aff0e1e0d31354e24c81f79cd57458f5a7dd003fc10a7ebf64255e0`.
- Model card license declaration: Apache-2.0. The model repository does not
  contain a separate license file at the pinned revision.
- Paper: <https://arxiv.org/abs/2512.16420>.

The paper names DNS4, MLS, MUSAN and FSD50K as training data. MLS and MUSAN are
published as CC BY 4.0; DNS Challenge data retains the terms of its component
sources. FSD50K explicitly contains a mixture including CC0, CC BY, CC BY-NC
and Sampling+ clips and warns commercial users to contact the authors:
<https://zenodo.org/records/4060432>. Consequently, the public information is
not sufficient to establish clean commercial provenance for redistributed
weights. Product integration would require clarification from the model
publisher even if the quality gate passed.

## Frozen interface

- ONNX IR 8, opset 17, no external tensor data.
- Input `spec`: float32 `[1, 1, 161, 2]`.
- Input `state_in`: float32 `[38256]`.
- Outputs: `spec` with the same shape and `state_out` `[38256]`.
- Sample rate 16 kHz, 320-sample window/FFT, 160-sample hop.
- Operators: `Add`, `Concat`, `Conv`, `Div`, `Flatten`, `Gather`, `Gemm`,
  `Log`, `MatMul`, `Mul`, `Pow`, `ReduceSum`, `Relu`, `Reshape`, `Sigmoid`,
  `Slice`, `Split`, `Sqrt`, `Squeeze`, `Sub`, `Tanh`, `Transpose`,
  `Unsqueeze`.
- CPUExecutionProvider load verified with ONNX Runtime 1.28.0.

The isolated lab used Python 3.12.3, NumPy 2.4.6, librosa 0.11.0, numba
0.66.0, llvmlite 0.48.0 and soundfile 0.14.1. `bench/run_dpdfnet_spike.py`
refuses overwrite, accepts only the frozen mono 16 kHz manifest, preserves all
raw inputs and measures model load, one-time JIT warm-up and steady-state RTF
separately.

## Reproduction outline

Use the Step 2 final manifest as input and a newly created output directory:

```text
<venv>/python bench/run_dpdfnet_spike.py <manifest.tsv> <new-output> \
  --model <baseline.onnx> [--attn-limit-db 9]
target/release/grunt-bone-rs --cpu bench <new-output>/corpus --validate-only
target/release/grunt-bone-rs --cpu bench <new-output>/corpus
```

Run enhancement twice, compare every output WAV digest, then run the ASR
benchmark twice. Do not copy the lab environment into the application.

## Results and decision

All 130 outputs preserve duration and are mono PCM16 at 16 kHz, with no
non-finite samples or clipping. Both configurations produced bit-identical WAVs
in two generations and identical WER in two ASR runs.

| Configuration | Historical macro-WER | Overall macro/micro-WER | Enhancement RTF | Decision |
| --- | ---: | ---: | ---: | --- |
| Full enhancement | 8.55% | 10.93% / 10.64% | 0.028548 | discard |
| Attenuation limited to 9 dB | 7.98% | 8.35% / 8.08% | 0.027507–0.027572 | discard |
| Raw guardrail | 6.90% | 8.68% / 8.62% | — | keep |

The 9 dB variant reduced v2 `quiet`/`fan` micro-WER to 0.00%/4.76%, but real
low/medium/high stationary-noise micro-WER regressed from 11.20%/12.00%/14.40%
to 14.40%/13.60%/17.60%. The confirmed clean regression triggers the common
early-stop rule. Phase B Rust/product integration and listening tests were not
started.
