#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'EOF'
Build a comparison manifest and signal-statistics report from completed Step 2 captures.

Usage:
  bench/build_mic_step2_manifest.sh OUTPUT_MANIFEST [--binary PATH] [--base PATH]
    [--captures PATH]

The command requires at least one complete session/speaker/device group. Each
group must contain quiet plus low, medium, and high stationary-noise conditions,
with all ten fixed/holdout phrases. OUTPUT_MANIFEST and its .stats.tsv and
.summary.tsv companions must not already exist.
EOF
}

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/.." && pwd)
captures="$repo_root/bench/samples/mic/v3/raw"
phrases="$script_dir/mic-step2-phrases.tsv"
base="$script_dir/mic-corpus.tsv"
binary=

(($# > 0)) || { usage >&2; exit 2; }
if [[ $1 == -h || $1 == --help ]]; then
    usage
    exit 0
fi
output=$1
shift
while (($#)); do
    case $1 in
        --binary)
            (($# >= 2)) || { echo "--binary requires a value" >&2; exit 2; }
            binary=$2
            shift 2
            ;;
        --base)
            (($# >= 2)) || { echo "--base requires a value" >&2; exit 2; }
            base=$2
            shift 2
            ;;
        --captures)
            (($# >= 2)) || { echo "--captures requires a value" >&2; exit 2; }
            captures=$2
            shift 2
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

stats="${output%.tsv}.stats.tsv"
summary="${output%.tsv}.summary.tsv"
for target in "$output" "$stats" "$summary"; do
    [[ ! -e $target ]] || { echo "refusing to overwrite existing output: $target" >&2; exit 1; }
done
[[ -d $captures ]] || { echo "Step 2 capture root not found: $captures" >&2; exit 1; }
[[ -f $base ]] || { echo "base manifest not found: $base" >&2; exit 1; }

if [[ -z $binary ]]; then
    (cd "$repo_root" && cargo build --release --no-default-features)
    binary="$repo_root/target/release/grunt-bone-rs"
elif [[ $binary != /* ]]; then
    binary=$(cd -- "$(dirname -- "$binary")" && pwd)/$(basename -- "$binary")
fi
[[ -x $binary ]] || { echo "executable not found: $binary" >&2; exit 1; }

mapfile -t metadata_files < <(find "$captures" -type f -name metadata.tsv -print | sort)
((${#metadata_files[@]} > 0)) || { echo "no completed Step 2 metadata found under $captures" >&2; exit 1; }

temporary_dir=$(mktemp -d)
cleanup() { rm -rf -- "$temporary_dir"; }
trap cleanup EXIT
rows="$temporary_dir/rows.tsv"
stat_rows="$temporary_dir/stats.tsv"
groups="$temporary_dir/groups.tsv"
: > "$rows"
: > "$stat_rows"
: > "$groups"

expected_meta_header=$'session_id\tsession_local\tspeaker\tdevice_id\tdevice_name\tcondition\tscenario\tlevel\tcapture_secs\tphrases_file'
for metadata in "${metadata_files[@]}"; do
    [[ $(head -n 1 "$metadata") == "$expected_meta_header" ]] || {
        echo "invalid metadata header: $metadata" >&2
        exit 1
    }
    IFS=$'\t' read -r session_id session_local speaker device_id device_name condition scenario level capture_secs phrases_file extra < <(sed -n '2p' "$metadata")
    [[ -z ${extra:-} && $capture_secs == 12 && $phrases_file == mic-step2-phrases.tsv ]] || {
        echo "invalid metadata row: $metadata" >&2
        exit 1
    }
    [[ $session_local =~ ^[0-9]{2}/[0-9]{2}/[0-9]{4}\ [0-9]{2}:[0-9]{2}:[0-9]{2}$ ]] || {
        echo "invalid European session timestamp in $metadata: $session_local" >&2
        exit 1
    }
    for id in "$session_id" "$speaker" "$device_id" "$condition"; do
        [[ $id =~ ^[a-zA-Z0-9._-]+$ ]] || { echo "unsafe metadata ID in $metadata: $id" >&2; exit 1; }
    done
    case "$condition:$scenario:$level" in
        quiet:quiet:quiet|noise-low:stationary-noise:low|noise-medium:stationary-noise:medium|noise-high:stationary-noise:high) ;;
        *) echo "inconsistent condition metadata: $metadata" >&2; exit 1 ;;
    esac
    condition_dir=$(dirname -- "$metadata")
    validation="$temporary_dir/validation-${session_id}-${speaker}-${device_id}-${condition}.log"
    "$binary" --cpu bench "$condition_dir" --validate-only > "$validation"
    grep -q '^VALIDATION samples=10 .* non_finite=0 .* status=ok$' "$validation" || {
        echo "invalid or incomplete condition: $condition_dir" >&2
        exit 1
    }
    printf '%s\t%s\t%s\t%s\n' "$session_id" "$speaker" "$device_id" "$condition" >> "$groups"

    while IFS=$'\t' read -r phrase_id split phrase; do
        [[ $phrase_id == phrase_id ]] && continue
        wav="$condition_dir/$phrase_id.wav"
        reference="$condition_dir/$phrase_id.txt"
        [[ -f $wav && -f $reference ]] || { echo "missing pair: $wav / $reference" >&2; exit 1; }
        [[ $(<"$reference") == "$phrase" ]] || { echo "reference differs from phrase list: $reference" >&2; exit 1; }
        audio_line=$(awk -v sample="$phrase_id" '$1 == "AUDIO" && $3 == "sample=" sample { print; exit }' "$validation")
        [[ -n $audio_line ]] || { echo "missing validation record for $wav" >&2; exit 1; }
        duration=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^duration_secs=/) { sub(/^duration_secs=/, "", $i); print $i } }' <<< "$audio_line")
        clipping=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^clipping=/) { sub(/^clipping=/, "", $i); print $i } }' <<< "$audio_line")
        clipped_samples=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^clipped_samples=/) { sub(/^clipped_samples=/, "", $i); print $i } }' <<< "$audio_line")
        peak=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^peak=/) { sub(/^peak=/, "", $i); print $i } }' <<< "$audio_line")
        rms=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^rms=/) { sub(/^rms=/, "", $i); print $i } }' <<< "$audio_line")
        dc_offset=$(awk '{ for (i=1; i<=NF; i++) if ($i ~ /^dc_offset=/) { sub(/^dc_offset=/, "", $i); print $i } }' <<< "$audio_line")
        awk -v clipping="$clipping" 'BEGIN { exit !(clipping <= 0.001) }' || {
            echo "clipping above 0.1% in $wav: $clipping" >&2
            exit 1
        }
        wav_relative=${wav#"$repo_root/"}
        reference_relative=${reference#"$repo_root/"}
        sample_id="step2-${session_id}-${speaker}-${device_id}-${condition}-${phrase_id}"
        manifest_scenario="step2-${session_id}-${device_id}-${condition}"
        printf '%s\tmic-step2\t%s\t%s\t%s\t%s\t16000\t%s\t%s\t%s\n' \
            "$sample_id" "$manifest_scenario" "$session_id" "$device_name" "$speaker" \
            "$duration" "$wav_relative" "$reference_relative" >> "$rows"
        printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
            "$sample_id" "$session_id" "$session_local" "$speaker" "$device_id" "$condition" "$split" \
            "$duration" "$peak" "$rms" "$dc_offset" "$clipping" "$clipped_samples" >> "$stat_rows"
    done < "$phrases"
done

awk -F '\t' '
    { key=$1 FS $2 FS $3; condition[key FS $4]=1; group[key]=1 }
    END {
        for (key in group) {
            count++
            required[1]="quiet"; required[2]="noise-low"; required[3]="noise-medium"; required[4]="noise-high"
            for (i=1; i<=4; i++) if (!(key FS required[i] in condition)) {
                print "incomplete group " key ": missing " required[i] > "/dev/stderr"
                failed=1
            }
        }
        if (count < 1) {
            print "need at least one complete session/speaker/device group; found " count > "/dev/stderr"
            failed=1
        }
        exit failed
    }
' "$groups"

mkdir -p "$(dirname -- "$output")"
cp -- "$base" "$output"
cat "$rows" >> "$output"
printf 'sample_id\tsession_id\tsession_local\tspeaker\tdevice_id\tcondition\tsplit\tduration_secs\tpeak\trms\tdc_offset\tclipping\tclipped_samples\n' > "$stats"
cat "$stat_rows" >> "$stats"
awk -F '\t' '
    BEGIN { OFS="\t"; print "condition", "samples", "mean_duration_secs", "mean_peak", "mean_rms", "max_abs_dc_offset", "max_clipping" }
    NR > 1 {
        condition=$6; count[condition]++; duration[condition]+=$8; peak[condition]+=$9; rms[condition]+=$10
        dc=$11+0; if (dc<0) dc=-dc; if (dc>max_dc[condition]) max_dc[condition]=dc
        clipping=$12+0; if (clipping>max_clipping[condition]) max_clipping[condition]=clipping
    }
    END {
        order[1]="quiet"; order[2]="noise-low"; order[3]="noise-medium"; order[4]="noise-high"
        for (i=1; i<=4; i++) {
            condition=order[i]
            printf "%s\t%d\t%.4f\t%.6f\t%.6f\t%.6f\t%.6f\n", condition, count[condition], duration[condition]/count[condition], peak[condition]/count[condition], rms[condition]/count[condition], max_dc[condition], max_clipping[condition]
        }
    }
' "$stats" > "$summary"

echo "Step 2 manifest: $output"
echo "Per-sample stats: $stats"
echo "Condition summary: $summary"
