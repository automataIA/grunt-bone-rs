#!/usr/bin/env bash
# Download real speech samples + reference transcripts and convert them to
# the 16 kHz mono 16-bit PCM WAV format the app requires.
#
# Sources (via HF datasets-server rows API):
#   - EN: openslr/librispeech_asr (config clean, split test) — CC-BY-4.0
#   - IT/FR/DE/ES: facebook/multilingual_librispeech — CC-BY-4.0
#
# Usage: ./prepare_samples.sh [samples_per_lang]
set -euo pipefail

PER_LANG="${1:-3}"
DIR="$(cd "$(dirname "$0")" && pwd)/samples"
mkdir -p "$DIR"

fetch() { # $1=code $2=dataset $3=config $4=text_field
  local code="$1" dataset="$2" config="$3" field="$4"
  echo "== $code ($dataset) =="
  local rows
  rows=$(curl -sf "https://datasets-server.huggingface.co/rows?dataset=${dataset}&config=${config}&split=test&offset=0&length=${PER_LANG}")
  for n in $(seq 0 $((PER_LANG - 1))); do
    local url text base
    url=$(echo "$rows" | jq -r ".rows[$n].row.audio[0].src")
    text=$(echo "$rows" | jq -r ".rows[$n].row.${field}")
    [ "$url" = "null" ] && continue
    base="${code}_$((n + 1))"
    curl -sf "$url" -o "$DIR/$base.audio"
    ffmpeg -y -loglevel error -i "$DIR/$base.audio" \
      -ar 16000 -ac 1 -sample_fmt s16 "$DIR/$base.wav"
    rm "$DIR/$base.audio"
    printf '%s\n' "$text" > "$DIR/$base.txt"
    echo "  $base.wav"
  done
}

fetch en "openslr%2Flibrispeech_asr" clean text
fetch it "facebook%2Fmultilingual_librispeech" italian transcript
fetch fr "facebook%2Fmultilingual_librispeech" french transcript
fetch de "facebook%2Fmultilingual_librispeech" german transcript
fetch es "facebook%2Fmultilingual_librispeech" spanish transcript

echo "done: $(ls "$DIR"/*.wav | wc -l) wav files in $DIR"
