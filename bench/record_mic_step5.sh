#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Record one native-48-kHz condition for the Step 5 RNNoise bake-off.

Usage:
  bench/record_mic_step5.sh <quiet|noise-low|noise-medium|noise-high> [--resume]

Run all four conditions to complete one 40-take session. Audio is saved before
the application's normal 48-to-16-kHz resampling, as PCM16 mono 48 kHz. The
fixed microphone is "Family 17h/19h HD Audio Controller Stereo analogico".

The microphone closes after every 12-second take. Existing WAV/TXT pairs are
never overwritten; use --resume only to continue an interrupted condition.
EOF
}

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
phrases="$script_dir/mic-step2-phrases.tsv"
binary="$repo_root/target/release/grunt-bone-rs"
captures_root="$repo_root/bench/samples/mic/v4/raw-48k"
active_session="$captures_root/.active-session.tsv"
device_name="Family 17h/19h HD Audio Controller Stereo analogico"
speaker=anonymous-01
device_id=onboard
condition=${1:-}
resume=false

if [[ -z $condition ]]; then
    usage >&2
    exit 2
fi
if [[ $condition == -h || $condition == --help ]]; then
    usage
    exit 0
fi
shift

while (($#)); do
    case $1 in
        --resume) resume=true ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

case $condition in
    quiet)
        scenario=quiet
        level=quiet
        instruction="Spegni le sorgenti di rumore controllabili."
        ;;
    noise-low)
        scenario=stationary-noise
        level=low
        instruction="Imposta il fruscio o la ventola al livello basso scelto e non spostarla."
        ;;
    noise-medium)
        scenario=stationary-noise
        level=medium
        instruction="Imposta la stessa sorgente al livello medio, senza cambiare il guadagno del microfono."
        ;;
    noise-high)
        scenario=stationary-noise
        level=high
        instruction="Imposta la stessa sorgente al livello alto, ma abbassalo se il segnale clippa."
        ;;
    *) echo "invalid condition: $condition" >&2; usage >&2; exit 2 ;;
esac

mkdir -p "$captures_root"
session_header=$'session_id\tsession_local'
if [[ -e $active_session ]]; then
    [[ $(head -n 1 "$active_session") == "$session_header" ]] || {
        echo "invalid active session state: $active_session" >&2
        exit 1
    }
    IFS=$'\t' read -r session_id session_local extra < <(sed -n '2p' "$active_session")
    [[ -z ${extra:-} && $session_id =~ ^[0-9]{8}-[0-9]{6}$ && -n $session_local ]] || {
        echo "invalid active session row: $active_session" >&2
        exit 1
    }
else
    $resume && { echo "cannot resume: no active Step 5 session" >&2; exit 1; }
    session_stamp=$(date '+%Y%m%d-%H%M%S|%d/%m/%Y %H:%M:%S')
    session_id=${session_stamp%%|*}
    session_local=${session_stamp#*|}
    printf '%s\n%s\t%s\n' "$session_header" "$session_id" "$session_local" > "$active_session"
fi

session_root="$captures_root/$session_id/$speaker/$device_id"
destination="$session_root/$condition"
metadata="$destination/metadata.tsv"
validation="$destination/validation.log"
metadata_header=$'session_id\tsession_local\tspeaker\tdevice_id\tdevice_name\tcondition\tscenario\tlevel\tcapture_secs\tsample_rate\tchannels\tbits\tphrases_file'
mapfile -t phrase_rows < <(tail -n +2 "$phrases")
[[ ${#phrase_rows[@]} == 10 ]] || {
    echo "invalid phrase list: expected 10 phrases, found ${#phrase_rows[@]}" >&2
    exit 1
}

expected_row=$(printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t12\t48000\t1\t16\tmic-step2-phrases.tsv' \
    "$session_id" "$session_local" "$speaker" "$device_id" "$device_name" \
    "$condition" "$scenario" "$level")
if [[ -e $metadata ]]; then
    $resume || { echo "refusing existing condition; use --resume: $destination" >&2; exit 1; }
    [[ $(head -n 1 "$metadata") == "$metadata_header" && $(sed -n '2p' "$metadata") == "$expected_row" ]] || {
        echo "existing metadata does not match this session: $metadata" >&2
        exit 1
    }
else
    mkdir -p "$destination"
    printf '%s\n%s\n' "$metadata_header" "$expected_row" > "$metadata"
fi

for phrase_row in "${phrase_rows[@]}"; do
    IFS=$'\t' read -r phrase_id split phrase extra <<< "$phrase_row"
    [[ -n $phrase_id && -n $split && -n $phrase && -z ${extra:-} ]] || {
        echo "invalid phrase row: $phrase_row" >&2
        exit 1
    }
    wav="$destination/$phrase_id.wav"
    txt="$destination/$phrase_id.txt"
    if [[ -e $wav || -e $txt ]]; then
        if $resume && [[ -f $wav && -f $txt && $(<"$txt") == "$phrase" ]]; then
            continue
        fi
        echo "incomplete or mismatched existing take: $wav / $txt" >&2
        exit 1
    fi
done

echo "Building the current standalone headless executable..."
(cd "$repo_root" && cargo build --release --no-default-features)
printf '\nSessione %s, condizione %s. %s\n' "$session_local" "$condition" "$instruction"
printf 'Mantieni distanza, orientamento e guadagno invariati. Lascia un secondo di fondo prima e dopo la frase.\n'

for phrase_index in "${!phrase_rows[@]}"; do
    IFS=$'\t' read -r phrase_id split phrase <<< "${phrase_rows[$phrase_index]}"
    take_number=$((phrase_index + 1))
    wav="$destination/$phrase_id.wav"
    txt="$destination/$phrase_id.txt"
    take_log="$destination/$phrase_id.capture.log"
    if [[ -f $wav && -f $txt ]]; then
        printf '\n[%d/10, %s, %s] Già registrata: %s\n' "$take_number" "$phrase_id" "$split" "$phrase"
        continue
    fi
    printf '\n[%d/10, %s, %s] %s\n' "$take_number" "$phrase_id" "$split" "$phrase"
    printf 'Premi Invio per avviare la registrazione %d/10... ' "$take_number"
    if ! IFS= read -r; then
        printf '\nInput chiuso; nessun audio creato. Riesegui con --resume.\n' >&2
        exit 1
    fi
    "$binary" capture "$wav" --seconds 12 --device "$device_name" --raw-48k --text "$phrase" \
        2> >(tee "$take_log" >&2)
    printf 'Microfono chiuso per questa take.\n'
done

validation_pattern='^VALIDATION files=10 sample_rate=48000 .* status=ok$'
if ! grep -q "$validation_pattern" "$validation" 2>/dev/null; then
    validation_attempt="$destination/validation-attempt-$(date '+%Y%m%d-%H%M%S').log"
    if ! (cd "$repo_root" && cargo run --release --quiet \
        --manifest-path bench/rnnoise-spike/Cargo.toml -- --validate-only "$destination") \
        > "$validation_attempt" 2>&1; then
        echo "condition validation failed; diagnostic kept in: $validation_attempt" >&2
        exit 1
    fi
    grep -q "$validation_pattern" "$validation_attempt" || {
        echo "condition validation produced an invalid report: $validation_attempt" >&2
        exit 1
    }
    mv -- "$validation_attempt" "$validation"
fi
printf '\nCondizione completata e validata: %s\n' "$destination"

session_complete=true
for required in quiet noise-low noise-medium noise-high; do
    grep -q "$validation_pattern" "$session_root/$required/validation.log" 2>/dev/null \
        || session_complete=false
done
if $session_complete; then
    mv -- "$active_session" "$session_root/session.tsv"
    printf 'Sessione Step 5 completa: %s (40 take native a 48 kHz).\n' "$session_local"
fi
