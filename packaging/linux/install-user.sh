#!/usr/bin/env bash
set -euo pipefail

bundle_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin_dir=${HOME:?HOME is not set}/.local/bin
data_dir=${XDG_DATA_HOME:-$HOME/.local/share}
applications_dir=$data_dir/applications
icons_dir=$data_dir/icons/hicolor/scalable/apps

for required in grunt-bone-rs grunt-bone-rs.desktop grunt-bone-rs.svg; do
  if [[ ! -f "$bundle_dir/$required" ]]; then
    printf 'ERROR: incomplete bundle, missing %s\n' "$required" >&2
    exit 1
  fi
done

install -d "$bin_dir" "$applications_dir" "$icons_dir"
install -m 0755 "$bundle_dir/grunt-bone-rs" "$bin_dir/grunt-bone-rs"
install -m 0644 "$bundle_dir/grunt-bone-rs.svg" "$icons_dir/grunt-bone-rs.svg"

awk -v executable="$bin_dir/grunt-bone-rs" '
  /^Exec=/ { print "Exec=" executable; next }
  { print }
' "$bundle_dir/grunt-bone-rs.desktop" >"$applications_dir/grunt-bone-rs.desktop"
chmod 0644 "$applications_dir/grunt-bone-rs.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$applications_dir" >/dev/null 2>&1 || true
fi

printf 'Installed grunt-bone-rs in %s\n' "$bin_dir"
printf 'Launch it once, then bind your desktop shortcut to:\n'
printf '  %s trigger dictation\n' "$bin_dir/grunt-bone-rs"
