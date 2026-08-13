#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Download a small licensed Hugging Face support corpus and create controlled
Italian clean/noisy pairs for Step 2.

Usage:
  bench/prepare_hf_noise_corpus.sh OUTPUT_DIR [extra Python options]

Example:
  bench/prepare_hf_noise_corpus.sh bench/samples/mic/support-hf

This is laboratory tooling only. It uses uv to run pinned Python packages in an
isolated environment; Python and Hugging Face are not product dependencies.
OUTPUT_DIR must not exist and downloaded/generated audio remains git-ignored.
EOF
}

if (($# == 0)); then
    usage >&2
    exit 2
fi
if [[ $1 == -h || $1 == --help ]]; then
    usage
    exit 0
fi
command -v uv >/dev/null || {
    echo "uv is required only for this optional laboratory command: https://docs.astral.sh/uv/" >&2
    exit 1
}

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
uv run \
    --no-project \
    --with 'datasets==4.0.0' \
    --with 'numpy==2.3.2' \
    --with 'soundfile==0.13.1' \
    python "$script_dir/prepare_hf_noise_corpus.py" "$@"
