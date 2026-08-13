#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Build and run the reproducible microphone raw/candidate comparison.

Usage:
  bench/run_mic_comparison.sh OUTPUT_DIR [options]

Options:
  --candidate <stationary-9db|none>  Candidate to compare (default: stationary-9db)
  --runs <N>                         Repetitions per configuration (default: 2)
  --manifest <PATH>                  Corpus manifest (default: bench/mic-corpus.tsv)
  --binary <PATH>                    Reuse an existing executable instead of building
  --prepare-only                     Validate and prepare corpora without running ASR

OUTPUT_DIR must not exist. Raw recordings are copied, never modified. Reports,
derived candidate WAVs, and the blind-listening playlist remain under OUTPUT_DIR.
EOF
}

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
manifest="$repo_root/bench/mic-corpus.tsv"
candidate=stationary-9db
runs=2
binary=
prepare_only=false

if (($# == 0)); then
    usage >&2
    exit 2
fi
output=$1
shift

while (($#)); do
    case $1 in
        --candidate)
            (($# >= 2)) || { echo "--candidate requires a value" >&2; exit 2; }
            candidate=$2
            shift 2
            ;;
        --runs)
            (($# >= 2)) || { echo "--runs requires a value" >&2; exit 2; }
            runs=$2
            shift 2
            ;;
        --manifest)
            (($# >= 2)) || { echo "--manifest requires a value" >&2; exit 2; }
            manifest=$2
            shift 2
            ;;
        --binary)
            (($# >= 2)) || { echo "--binary requires a value" >&2; exit 2; }
            binary=$2
            shift 2
            ;;
        --prepare-only)
            prepare_only=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

[[ $candidate == stationary-9db || $candidate == none ]] || {
    echo "unsupported candidate: $candidate" >&2
    exit 2
}
[[ $runs =~ ^[1-9][0-9]*$ ]] || { echo "--runs must be a positive integer" >&2; exit 2; }
[[ -f $manifest ]] || { echo "manifest not found: $manifest" >&2; exit 1; }
[[ ! -e $output ]] || { echo "refusing to overwrite existing output: $output" >&2; exit 1; }

if [[ -z $binary ]]; then
    (cd "$repo_root" && cargo build --release --no-default-features)
    binary="$repo_root/target/release/grunt-bone-rs"
elif [[ $binary != /* ]]; then
    binary=$(cd -- "$(dirname -- "$binary")" && pwd)/$(basename -- "$binary")
fi
[[ -x $binary ]] || { echo "executable not found: $binary" >&2; exit 1; }

mkdir -p "$output/corpora/raw"
expected="$output/manifest-expected.tsv"
printf 'sample_id\tduration_secs\n' > "$expected"

header=$(head -n 1 "$manifest")
expected_header=$'sample_id\tcorpus\tscenario\tsession\tdevice\tspeaker\tsample_rate_hz\tduration_secs\twav\treference'
[[ $header == "$expected_header" ]] || { echo "invalid manifest header: $manifest" >&2; exit 1; }

declare -A seen=()
sample_total=0
while IFS=$'\t' read -r sample_id corpus scenario session device speaker rate duration wav reference extra; do
    [[ -n $sample_id ]] || continue
    [[ -z ${extra:-} ]] || { echo "too many columns for $sample_id" >&2; exit 1; }
    for value in "$corpus" "$scenario" "$session" "$device" "$speaker" "$rate" "$duration" "$wav" "$reference"; do
        [[ -n $value ]] || { echo "empty manifest field for $sample_id" >&2; exit 1; }
    done
    [[ $sample_id =~ ^[a-zA-Z0-9._-]+$ ]] || { echo "unsafe sample_id: $sample_id" >&2; exit 1; }
    [[ $scenario =~ ^[a-zA-Z0-9._-]+$ ]] || { echo "unsafe scenario: $scenario" >&2; exit 1; }
    [[ $rate == 16000 ]] || { echo "unsupported sample rate for $sample_id: $rate" >&2; exit 1; }
    [[ -z ${seen[$sample_id]:-} ]] || { echo "duplicate sample_id: $sample_id" >&2; exit 1; }
    seen[$sample_id]=1

    [[ $wav == /* ]] || wav="$repo_root/$wav"
    [[ $reference == /* ]] || reference="$repo_root/$reference"
    [[ -f $wav ]] || { echo "missing WAV for $sample_id: $wav" >&2; exit 1; }
    [[ -f $reference ]] || { echo "missing reference for $sample_id: $reference" >&2; exit 1; }

    destination="$output/corpora/raw/$scenario"
    mkdir -p "$destination"
    cp -p -- "$wav" "$destination/$sample_id.wav"
    cp -p -- "$reference" "$destination/$sample_id.txt"
    printf '%s\t%s\n' "$sample_id" "$duration" >> "$expected"
    ((sample_total += 1))
done < <(tail -n +2 "$manifest")

((sample_total > 0)) || { echo "manifest has no samples: $manifest" >&2; exit 1; }
cp -p -- "$manifest" "$output/manifest.tsv"

validate_corpus() {
    local corpus_dir=$1
    local validation_log=$2
    "$binary" --cpu bench "$corpus_dir" --validate-only > "$validation_log"
    grep -q "^VALIDATION samples=$sample_total .* non_finite=0 .* status=ok$" "$validation_log" || {
        echo "unexpected validation summary in $validation_log" >&2
        exit 1
    }
}

validate_durations() {
    local validation_log=$1
    awk '
        NR == FNR {
            if (FNR > 1) { expected[$1] = $2; expected_count++ }
            next
        }
        $1 == "AUDIO" {
            sample = ""; duration = ""
            for (i = 2; i <= NF; i++) {
                split($i, part, "=")
                if (part[1] == "sample") sample = part[2]
                if (part[1] == "duration_secs") duration = part[2]
            }
            if (!(sample in expected)) {
                print "validation contains unmanifested sample: " sample > "/dev/stderr"
                failed = 1
            } else {
                delta = duration - expected[sample]
                if (delta < 0) delta = -delta
                if (delta > 0.00011) {
                    print "duration mismatch for " sample ": expected " expected[sample] ", got " duration > "/dev/stderr"
                    failed = 1
                }
                found++
            }
        }
        END {
            if (found != expected_count) {
                print "validated " found " samples, expected " expected_count > "/dev/stderr"
                failed = 1
            }
            exit failed
        }
    ' "$expected" "$validation_log"
}

validate_corpus "$output/corpora/raw" "$output/raw-validation.log"
validate_durations "$output/raw-validation.log"

if [[ $candidate == stationary-9db ]]; then
    candidate_dir="$output/corpora/$candidate"
    mkdir -p "$candidate_dir"
    : > "$output/$candidate-preprocess.log"
    while IFS=$'\t' read -r sample_id _; do
        [[ $sample_id == sample_id ]] && continue
        raw_wav=$(find "$output/corpora/raw" -type f -name "$sample_id.wav" -print -quit)
        raw_txt=${raw_wav%.wav}.txt
        scenario=$(basename -- "$(dirname -- "$raw_wav")")
        mkdir -p "$candidate_dir/$scenario"
        "$binary" clean-noise "$raw_wav" "$candidate_dir/$scenario/$sample_id.wav" \
            --reduction-db 9 2>> "$output/$candidate-preprocess.log"
        cp -p -- "$raw_txt" "$candidate_dir/$scenario/$sample_id.txt"
    done < "$expected"
    validate_corpus "$candidate_dir" "$output/$candidate-validation.log"
    validate_durations "$output/$candidate-validation.log"

    awk '
        match($0, /RTF [0-9.]+/) {
            value = substr($0, RSTART + 4, RLENGTH - 4)
            sum += value
            count++
        }
        END {
            if (count == 0) exit 1
            printf "candidate\tsamples\tmean_external_preprocess_rtf\nstationary-9db\t%d\t%.6f\n", count, sum / count
        }
    ' "$output/$candidate-preprocess.log" > "$output/preprocess-summary.tsv"

    mkdir -p "$output/listening"
    printf 'item\tscenario\tsample_id\tfile_a\tfile_b\n' > "$output/listening/playlist.tsv"
    printf 'item\ta_method\tb_method\n' > "$output/listening/key.tsv"
    item=0
    while IFS=$'\t' read -r sample_id _; do
        [[ $sample_id == sample_id ]] && continue
        [[ $sample_id == v2-quiet-* || $sample_id == v2-fan-* ]] || continue
        raw_wav=$(find "$output/corpora/raw" -type f -name "$sample_id.wav" -print -quit)
        candidate_wav=$(find "$candidate_dir" -type f -name "$sample_id.wav" -print -quit)
        scenario=$(basename -- "$(dirname -- "$raw_wav")")
        ((item += 1))
        label=$(printf '%02d' "$item")
        if (( $(printf '%s' "$sample_id" | cksum | awk '{print $1}') % 2 )); then
            cp -p -- "$raw_wav" "$output/listening/${label}_A.wav"
            cp -p -- "$candidate_wav" "$output/listening/${label}_B.wav"
            methods=$'raw\tstationary-9db'
        else
            cp -p -- "$candidate_wav" "$output/listening/${label}_A.wav"
            cp -p -- "$raw_wav" "$output/listening/${label}_B.wav"
            methods=$'stationary-9db\traw'
        fi
        printf '%s\t%s\t%s\t%s_A.wav\t%s_B.wav\n' "$label" "$scenario" "$sample_id" "$label" "$label" >> "$output/listening/playlist.tsv"
        printf '%s\t%s\n' "$label" "$methods" >> "$output/listening/key.tsv"
    done < "$expected"
fi

if $prepare_only; then
    echo "Prepared and validated $sample_total samples in $output"
    exit 0
fi

printf 'configuration\trun\trecord\n' > "$output/summary.tsv"
accuracy_signature() {
    awk '
        /^(SCENARIO|BENCH) / {
            printf "%s", $1
            for (i = 2; i <= NF; i++) {
                if ($i ~ /^(name|samples|sample_count|non_finite|mean_wer|micro_wer|clipping)=/) printf " %s", $i
            }
            print ""
        }
    ' "$1"
}

run_configuration() {
    local name=$1
    local corpus_dir=$2
    local first_signature=
    local run log signature
    for ((run = 1; run <= runs; run++)); do
        log="$output/${name}-run-${run}.log"
        "$binary" --cpu bench "$corpus_dir" | tee "$log"
        while IFS= read -r record; do
            printf '%s\t%s\t%s\n' "$name" "$run" "$record" >> "$output/summary.tsv"
        done < <(grep -E '^(SCENARIO|BENCH) ' "$log")
        signature=$(accuracy_signature "$log")
        if [[ -z $first_signature ]]; then
            first_signature=$signature
        elif [[ $signature != "$first_signature" ]]; then
            echo "non-reproducible accuracy metrics for $name between run 1 and run $run" >&2
            exit 1
        fi
    done
}

run_configuration raw "$output/corpora/raw"
if [[ $candidate != none ]]; then
    run_configuration "$candidate" "$output/corpora/$candidate"
fi

echo "Comparison completed: $output/summary.tsv"
echo "Blind playlist: $output/listening/playlist.tsv (keep key.tsv hidden while listening)"
