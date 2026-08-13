#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Record one condition of the Step 2 stationary-noise corpus.

Usage:
  bench/record_mic_step2.sh <quiet|noise-low|noise-medium|noise-high> [--resume]

Run all four conditions to complete one 40-take session. The first command
creates a session using local time in European 24-hour format (dd/mm/yyyy
HH:MM:SS); the following conditions automatically reuse it. Each invocation
records ten phrases and then validates format and signal stats.
The microphone is open only while the capture command is running; after each
12-second take it closes before the script asks you to continue.

The fixed device is "Family 17h/19h HD Audio Controller Stereo analogico".
Existing takes are never overwritten. --resume skips complete pairs after an
interrupted run.
EOF
}

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
phrases="$script_dir/mic-step2-phrases.tsv"
binary="$repo_root/target/release/grunt-bone-rs"
captures_root="$repo_root/bench/samples/mic/v3/raw"
active_session="$captures_root/.active-session.tsv"
speaker=anonymous-01
device_id=onboard
device_name="Family 17h/19h HD Audio Controller Stereo analogico"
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
        --resume)
            resume=true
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
    *)
        echo "invalid condition: $condition" >&2
        usage >&2
        exit 2
        ;;
esac

mkdir -p "$captures_root"
session_state_header=$'session_id\tsession_local'
if [[ -e $active_session ]]; then
    [[ $(head -n 1 "$active_session") == "$session_state_header" ]] || {
        echo "invalid active session state: $active_session" >&2
        exit 1
    }
    IFS=$'\t' read -r session_id session_local extra < <(sed -n '2p' "$active_session")
    [[ -z ${extra:-} && $session_id =~ ^[0-9]{8}-[0-9]{6}$ && -n $session_local ]] || {
        echo "invalid active session row: $active_session" >&2
        exit 1
    }
else
    $resume && { echo "cannot resume: no active Step 2 session" >&2; exit 1; }
    session_stamp=$(date '+%Y%m%d-%H%M%S|%d/%m/%Y %H:%M:%S')
    session_id=${session_stamp%%|*}
    session_local=${session_stamp#*|}
    printf '%s\n%s\t%s\n' "$session_state_header" "$session_id" "$session_local" > "$active_session"
fi

session_root="$captures_root/$session_id/$speaker/$device_id"
destination="$session_root/$condition"
metadata="$destination/metadata.tsv"
validation="$destination/validation.log"
expected_header=$'session_id\tsession_local\tspeaker\tdevice_id\tdevice_name\tcondition\tscenario\tlevel\tcapture_secs\tphrases_file'
mapfile -t phrase_rows < <(tail -n +2 "$phrases")
[[ ${#phrase_rows[@]} == 10 ]] || {
    echo "invalid phrase list: expected 10 phrases, found ${#phrase_rows[@]}" >&2
    exit 1
}

if [[ -e $metadata ]]; then
    $resume || { echo "refusing existing condition; use --resume only after checking it: $destination" >&2; exit 1; }
    [[ $(head -n 1 "$metadata") == "$expected_header" ]] || {
        echo "invalid existing metadata: $metadata" >&2
        exit 1
    }
    expected_row=$(printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t12\tmic-step2-phrases.tsv' \
        "$session_id" "$session_local" "$speaker" "$device_id" "$device_name" "$condition" "$scenario" "$level")
    [[ $(sed -n '2p' "$metadata") == "$expected_row" ]] || {
        echo "existing metadata does not match these arguments: $metadata" >&2
        exit 1
    }
else
    mkdir -p "$destination"
    printf '%s\n' "$expected_header" > "$metadata"
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t12\tmic-step2-phrases.tsv\n' \
        "$session_id" "$session_local" "$speaker" "$device_id" "$device_name" "$condition" "$scenario" "$level" >> "$metadata"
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
        if $resume && [[ -f $wav && -f $txt ]] && [[ $(<"$txt") == "$phrase" ]]; then
            printf 'Salto coppia completa già presente: %s\n' "$phrase_id"
            continue
        fi
        echo "incomplete or mismatched existing take: $wav / $txt" >&2
        exit 1
    fi
done

echo "Building the current standalone headless executable..."
(cd "$repo_root" && cargo build --release --no-default-features)

printf '\nSessione %s, condizione %s. %s\n' "$session_local" "$condition" "$instruction"
printf 'Mantieni distanza, orientamento e guadagno invariati per tutta la sessione.\n'
printf 'Lascia circa un secondo di fondo prima e dopo la frase.\n'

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
        printf '\nInput chiuso prima della registrazione %d/10; nessun audio creato.\n' "$take_number" >&2
        printf 'Riesegui lo stesso comando con --resume da un terminale interattivo.\n' >&2
        exit 1
    fi
    printf 'Avvio registrazione %d/10. Parla dopo il messaggio "speak now".\n' "$take_number"
    # `capture --device` fails before recording if CPAL opens a different
    # microphone, so success is a stable contract rather than a parsed log.
    "$binary" capture "$wav" --seconds 12 --device "$device_name" --text "$phrase" \
        2> >(tee "$take_log" >&2)
    printf 'Microfono chiuso per questa take.\n'
done

"$binary" --cpu bench "$destination" --validate-only > "$validation"
audio_count=$(grep -c '^AUDIO ' "$validation")
[[ $audio_count == 10 ]] || { echo "validation found $audio_count samples, expected 10" >&2; exit 1; }
grep -q '^VALIDATION samples=10 .* non_finite=0 .* status=ok$' "$validation" || {
    echo "condition validation failed: $validation" >&2
    exit 1
}
awk '
    $1 == "AUDIO" {
        clipping = 0
        for (i = 2; i <= NF; i++) {
            split($i, field, "=")
            if (field[1] == "clipping") clipping = field[2] + 0
        }
        if (clipping > 0.001) {
            print "clipping above 0.1% in " $3 ": " clipping * 100 "%" > "/dev/stderr"
            failed = 1
        }
    }
    END { exit failed }
' "$validation"

printf '\nCondizione completata e validata: %s\n' "$destination"
printf 'Statistiche: %s\n' "$validation"

session_complete=true
for required_condition in quiet noise-low noise-medium noise-high; do
    [[ -f "$session_root/$required_condition/validation.log" ]] || session_complete=false
done
if $session_complete; then
    mv -- "$active_session" "$session_root/session.tsv"
    printf 'Sessione completa: %s (40 take).\n' "$session_local"
fi
