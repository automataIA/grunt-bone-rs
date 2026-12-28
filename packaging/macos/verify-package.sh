#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "Usage: $0 <grunt-bone-rs.app> <version> [arch]" >&2
    exit 2
fi

app=$1
version=$2
arch=${3:-}
exe="$app/Contents/MacOS/grunt-bone-rs"
plist="$app/Contents/Info.plist"

[[ -d "$app" ]] || { echo "Missing app bundle: $app" >&2; exit 1; }
[[ -x "$exe" ]] || { echo "Missing executable: $exe" >&2; exit 1; }
[[ -f "$plist" ]] || { echo "Missing Info.plist: $plist" >&2; exit 1; }
[[ -f "$app/Contents/Resources/icon.icns" ]] || { echo "Missing icon.icns" >&2; exit 1; }

for license in LICENSE-MIT LICENSE-APACHE; do
    [[ -s "$app/Contents/Resources/$license" ]] || {
        echo "Missing $license" >&2
        exit 1
    }
done

if command -v plutil >/dev/null 2>&1 && [[ -x /usr/libexec/PlistBuddy ]]; then
    plutil -lint "$plist" >/dev/null
    bundle_id=$( /usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist" )
    bundle_version=$( /usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist" )
    [[ "$bundle_id" == "io.github.automataia.grunt-bone-rs" ]] || { echo "Unexpected bundle identifier: $bundle_id" >&2; exit 1; }
    [[ "$bundle_version" == "$version" ]] || { echo "Bundle version mismatch: $bundle_version" >&2; exit 1; }
    codesign --verify --deep --strict "$app"
fi

reported_version=$("$exe" --version 2>&1) || {
    echo "Bundled executable failed --version:" >&2
    echo "$reported_version" >&2
    exit 1
}
[[ "$reported_version" == "grunt-bone-rs $version" ]] || {
    echo "Executable version mismatch: expected $version, got: $reported_version" >&2
    exit 1
}

if [[ -n "$arch" ]] && command -v lipo >/dev/null 2>&1; then
    lipo -archs "$exe" | tr ' ' '\n' | grep -Fxq "$arch" || {
        echo "Executable does not contain requested architecture $arch" >&2
        exit 1
    }
fi

echo "Verified $app: $reported_version${arch:+ ($arch)}"
