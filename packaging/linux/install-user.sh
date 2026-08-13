#!/usr/bin/env bash
set -euo pipefail

autostart=1
for argument in "$@"; do
  case $argument in
    --no-autostart) autostart=0 ;;
    *)
      printf 'Usage: %s [--no-autostart]\n' "$0" >&2
      exit 2
      ;;
  esac
done

bundle_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin_dir=${HOME:?HOME is not set}/.local/bin
data_dir=${XDG_DATA_HOME:-$HOME/.local/share}
config_dir=${XDG_CONFIG_HOME:-$HOME/.config}
applications_dir=$data_dir/applications
autostart_dir=$config_dir/autostart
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

# The daemon must already run for the `trigger` shortcuts to reach it, so
# start it with the session. A second copy is harmless: the daemon exits
# when it finds one already listening on the IPC socket.
if [[ $autostart -eq 1 ]]; then
  install -d "$autostart_dir"
  {
    cat "$applications_dir/grunt-bone-rs.desktop"
    printf 'X-GNOME-Autostart-enabled=true\n'
  } >"$autostart_dir/grunt-bone-rs.desktop"
  chmod 0644 "$autostart_dir/grunt-bone-rs.desktop"
fi

printf 'Installed grunt-bone-rs in %s\n' "$bin_dir"
if [[ $autostart -eq 1 ]]; then
  printf 'Autostart: %s (remove that file to disable it)\n' \
    "$autostart_dir/grunt-bone-rs.desktop"
fi
printf 'On COSMIC, bind the shortcuts with:\n'
printf '  %s install-shortcuts\n' "$bin_dir/grunt-bone-rs"
printf 'On other desktops, bind a global shortcut by hand to:\n'
printf '  %s trigger dictation\n' "$bin_dir/grunt-bone-rs"
