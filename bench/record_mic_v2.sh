#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Record the five paired Italian microphone samples for the v2 raw benchmark.

Usage:
  bench/record_mic_v2.sh <quiet|fan|keyboard> [--device "exact device name"]

Examples:
  bench/record_mic_v2.sh quiet
  bench/record_mic_v2.sh keyboard --device "Family 17h/19h HD Audio Controller Stereo analogico"

The destination is bench/samples/mic/v2/raw/<scenario>. Existing WAV/TXT
pairs are never overwritten. With no --device, the microphone selected in the
application settings (or the system default) is used.
EOF
}

if [[ ${1:-} == "--help" || ${1:-} == "-h" ]]; then
    usage
    exit 0
fi

scenario=${1:-}
if [[ -z $scenario ]]; then
    usage >&2
    exit 2
fi
shift

case "$scenario" in
    quiet)
        condition="ambiente silenzioso"
        ;;
    fan)
        condition="ventola accesa nella posizione prevista dal test"
        ;;
    keyboard)
        condition="digita durante tutta la frase"
        ;;
    *)
        printf 'Scenario non valido: %s\n\n' "$scenario" >&2
        usage >&2
        exit 2
        ;;
esac

device_args=()
while (( $# > 0 )); do
    case "$1" in
        --device)
            if (( $# < 2 )) || [[ -z $2 ]]; then
                printf 'Errore: --device richiede un nome non vuoto.\n' >&2
                exit 2
            fi
            device_args=(--device "$2")
            shift 2
            ;;
        *)
            printf 'Opzione sconosciuta: %s\n\n' "$1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

texts=(
    "Questa mattina ho chiuso la finestra perché il traffico faceva troppo rumore."
    "Giulia sceglie cinque file dal progetto, poi li copia nella cartella azzurra."
    "Prendi il microfono blu, collegalo al computer e verifica che il volume sia stabile."
    "Mentre scrivo un messaggio, la ventola gira piano e la tastiera scatta velocemente."
    "L’ingegnere aggiorna il modello locale e controlla qualità, velocità, memoria e spazio."
)

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
destination="$repo_root/bench/samples/mic/v2/raw/$scenario"
binary="$repo_root/target/release/grunt-bone-rs"

# Fail before recording anything if this scenario is already partially or
# completely present. The capture command also refuses individual overwrites.
for index in "${!texts[@]}"; do
    number=$(printf '%02d' "$((index + 1))")
    if [[ -e "$destination/it_${number}.wav" || -e "$destination/it_${number}.txt" ]]; then
        printf 'Destinazione già presente: %s/it_%s.wav o .txt\n' \
            "$destination" "$number" >&2
        printf 'Sposta o rinomina l’intera cartella prima di ripetere lo scenario.\n' >&2
        exit 1
    fi
done

mkdir -p "$destination"

printf 'Compilazione della versione corrente...\n'
cargo build \
    --manifest-path "$repo_root/Cargo.toml" \
    --release \
    --no-default-features

printf '\nRegistrazione v2/raw/%s: %s.\n' "$scenario" "$condition"
printf 'Mantieni invariati distanza, orientamento e guadagno del microfono.\n'

for index in "${!texts[@]}"; do
    number=$(printf '%02d' "$((index + 1))")
    wav="$destination/it_${number}.wav"

    printf '\n[%s/05] %s\n' "$number" "${texts[$index]}"
    read -r -p 'Premi Invio quando sei pronto a parlare...'

    "$binary" capture "$wav" \
        --seconds 10 \
        "${device_args[@]}" \
        --text "${texts[$index]}"
done

printf '\nScenario completato: %s\n' "$destination"
printf 'Benchmark suggerito:\n'
printf '  cargo run --release --no-default-features -- bench bench/samples/mic/v2 --cpu\n'
