#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Audit a Linux CPU release artifact without modifying it.

Usage:
  scripts/audit-linux-release.sh [path/to/grunt-bone-rs]

The check requires file, readelf, ldd, sha256sum and gzip. It rejects a
non-x86-64 ELF, unresolved shared libraries, GPU runtime dependencies and an
embedded RPATH/RUNPATH. It also prints size, checksum and direct system-library
requirements for release notes. Set GRUNT_BONE_MAX_GLIBC (for example 2.35) to
reject an artifact that requires a newer glibc.
EOF
}

case "${1:-}" in
  -h|--help)
    usage
    exit 0
    ;;
esac

binary=${1:-target/release/grunt-bone-rs}
if [[ ! -f "$binary" ]]; then
  printf 'ERROR: release binary not found: %s\n' "$binary" >&2
  exit 2
fi

for command_name in file readelf ldd sha256sum gzip; do
  if ! command -v "$command_name" >/dev/null 2>&1; then
    printf 'ERROR: required audit command not found: %s\n' "$command_name" >&2
    exit 2
  fi
done

file_summary=$(file -b "$binary")
if [[ "$file_summary" != *"ELF 64-bit"* || "$file_summary" != *"x86-64"* ]]; then
  printf 'ERROR: expected an x86-64 ELF release binary, got: %s\n' "$file_summary" >&2
  exit 1
fi

dynamic_section=$(readelf -d "$binary")
if grep -Eq '\((RPATH|RUNPATH)\)' <<<"$dynamic_section"; then
  printf 'ERROR: CPU artifact embeds an RPATH/RUNPATH\n' >&2
  exit 1
fi

version_info=$(readelf --version-info "$binary")
max_glibc=$(grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' <<<"$version_info" | sort -Vu | tail -n 1)
max_glibcxx=$(grep -oE 'GLIBCXX_[0-9]+(\.[0-9]+)+' <<<"$version_info" | sort -Vu | tail -n 1)
if [[ -n "${GRUNT_BONE_MAX_GLIBC:-}" ]]; then
  actual_glibc=${max_glibc#GLIBC_}
  newest_version=$(printf '%s\n%s\n' "$actual_glibc" "$GRUNT_BONE_MAX_GLIBC" | sort -Vu | tail -n 1)
  if [[ "$newest_version" != "$GRUNT_BONE_MAX_GLIBC" ]]; then
    printf 'ERROR: artifact requires glibc %s, newer than allowed %s\n' \
      "$actual_glibc" "$GRUNT_BONE_MAX_GLIBC" >&2
    exit 1
  fi
fi

ldd_output=$(ldd "$binary")
if grep -q 'not found' <<<"$ldd_output"; then
  printf 'ERROR: unresolved shared libraries:\n%s\n' "$ldd_output" >&2
  exit 1
fi
if grep -Eqi 'cuda|cudnn|vulkan|onnxruntime' <<<"$ldd_output"; then
  printf 'ERROR: CPU artifact unexpectedly requires a GPU/ONNX shared library:\n%s\n' \
    "$ldd_output" >&2
  exit 1
fi

installed_bytes=$(stat -c '%s' "$binary")
compressed_bytes=$(gzip -9 -c "$binary" | wc -c)
checksum=$(sha256sum "$binary" | awk '{print $1}')
needed=$(awk '/\(NEEDED\)/ {gsub(/\[|\]/, "", $NF); print $NF}' <<<"$dynamic_section")

printf 'status=pass\n'
printf 'artifact=%s\n' "$binary"
printf 'format=%s\n' "$file_summary"
printf 'installed_bytes=%s\n' "$installed_bytes"
printf 'gzip_bytes=%s\n' "$compressed_bytes"
printf 'sha256=%s\n' "$checksum"
printf 'max_glibc=%s\n' "${max_glibc:-none}"
printf 'max_glibcxx=%s\n' "${max_glibcxx:-none}"
printf 'direct_shared_libraries=%s\n' "$(paste -sd, <<<"$needed")"
