#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Build the portable tarball and Debian package for the Linux CPU release.

Usage:
  scripts/package-linux-release.sh BINARY VERSION OUTPUT_DIR [MAINTAINER]

VERSION must be a stable SemVer without a leading v, for example 0.3.0.
Existing output files are never overwritten. dpkg-shlibdeps derives the Debian
runtime dependencies from the exact release binary instead of a hard-coded list.
EOF
}

if [[ $# -lt 3 || $# -gt 4 ]]; then
  usage >&2
  exit 2
fi

binary=$1
version=$2
output_dir=$3
maintainer=${4:-grunt-bone-rs maintainers <noreply@localhost>}

if [[ ! -f "$binary" ]]; then
  printf 'ERROR: release binary not found: %s\n' "$binary" >&2
  exit 2
fi
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  printf 'ERROR: VERSION must be stable SemVer without v: %s\n' "$version" >&2
  exit 2
fi
if [[ "$maintainer" == *$'\n'* || -z "$maintainer" ]]; then
  printf 'ERROR: invalid Debian maintainer value\n' >&2
  exit 2
fi

for command_name in desktop-file-validate dpkg-deb dpkg-shlibdeps install tar gzip; do
  if ! command -v "$command_name" >/dev/null 2>&1; then
    printf 'ERROR: required packaging command not found: %s\n' "$command_name" >&2
    exit 2
  fi
done

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
binary=$(realpath "$binary")
mkdir -p "$output_dir"
output_dir=$(realpath "$output_dir")

archive_name="grunt-bone-rs-v${version}-x86_64-unknown-linux-gnu.tar.gz"
deb_name="grunt-bone-rs_${version}_amd64.deb"
archive_path=$output_dir/$archive_name
deb_path=$output_dir/$deb_name

for output in "$archive_path" "$deb_path"; do
  if [[ -e "$output" ]]; then
    printf 'ERROR: refusing to overwrite existing output: %s\n' "$output" >&2
    exit 2
  fi
done

desktop_file=$repo_root/packaging/linux/grunt-bone-rs.desktop
desktop_file_validate_output=$(desktop-file-validate "$desktop_file" 2>&1) || {
  printf 'ERROR: invalid desktop file:\n%s\n' "$desktop_file_validate_output" >&2
  exit 1
}

work_dir=$(mktemp -d)
cleanup() {
  rm -rf -- "$work_dir"
}
trap cleanup EXIT

bundle_name="grunt-bone-rs-v${version}-x86_64-unknown-linux-gnu"
bundle_dir=$work_dir/$bundle_name
install -d "$bundle_dir"
install -m 0755 "$binary" "$bundle_dir/grunt-bone-rs"
install -m 0755 "$repo_root/packaging/linux/install-user.sh" "$bundle_dir/install-user.sh"
install -m 0644 "$desktop_file" "$bundle_dir/grunt-bone-rs.desktop"
install -m 0644 "$repo_root/assets/icon.svg" "$bundle_dir/grunt-bone-rs.svg"
install -m 0644 "$repo_root/README.md" "$bundle_dir/README.md"
install -m 0644 "$repo_root/LICENSE-MIT" "$bundle_dir/LICENSE-MIT"
install -m 0644 "$repo_root/LICENSE-APACHE" "$bundle_dir/LICENSE-APACHE"

tar \
  --sort=name \
  --mtime='UTC 1970-01-01' \
  --owner=0 --group=0 --numeric-owner \
  -C "$work_dir" -czf "$archive_path" "$bundle_name"

package_root=$work_dir/debian/grunt-bone-rs
install -d "$package_root/DEBIAN"
install -Dm0755 "$binary" "$package_root/usr/bin/grunt-bone-rs"
install -Dm0644 "$desktop_file" \
  "$package_root/usr/share/applications/grunt-bone-rs.desktop"
install -Dm0644 "$repo_root/assets/icon.svg" \
  "$package_root/usr/share/icons/hicolor/scalable/apps/grunt-bone-rs.svg"
install -Dm0644 "$repo_root/README.md" \
  "$package_root/usr/share/doc/grunt-bone-rs/README.md"
install -Dm0644 "$repo_root/LICENSE-MIT" \
  "$package_root/usr/share/doc/grunt-bone-rs/LICENSE-MIT"
install -Dm0644 "$repo_root/LICENSE-APACHE" \
  "$package_root/usr/share/doc/grunt-bone-rs/LICENSE-APACHE"
gzip -9n -c "$repo_root/CHANGELOG.md" \
  >"$package_root/usr/share/doc/grunt-bone-rs/changelog.gz"
chmod 0644 "$package_root/usr/share/doc/grunt-bone-rs/changelog.gz"

# dpkg-shlibdeps expects a Debian source-control file in the working directory.
install -d "$work_dir/debian"
cat >"$work_dir/debian/control" <<'EOF'
Source: grunt-bone-rs
Section: utils
Priority: optional

Package: grunt-bone-rs
Architecture: any
Description: Offline speech-to-text dictation
EOF

dependency_line=$(
  cd "$work_dir"
  dpkg-shlibdeps -O -e"debian/grunt-bone-rs/usr/bin/grunt-bone-rs"
)
dependencies=${dependency_line#shlibs:Depends=}
if [[ -z "$dependencies" || "$dependencies" == "$dependency_line" ]]; then
  printf 'ERROR: dpkg-shlibdeps did not produce runtime dependencies\n' >&2
  exit 1
fi

installed_size=$(du -sk "$package_root" | awk '{print $1}')
cat >"$package_root/DEBIAN/control" <<EOF
Package: grunt-bone-rs
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: $maintainer
Installed-Size: $installed_size
Depends: $dependencies
Description: Offline speech-to-text dictation
 Hold a shortcut, speak, and transcribe locally with the Parakeet STT model.
EOF

dpkg-deb --root-owner-group --build "$package_root" "$deb_path" >/dev/null

printf 'archive=%s\n' "$archive_path"
printf 'deb=%s\n' "$deb_path"
printf 'depends=%s\n' "$dependencies"
