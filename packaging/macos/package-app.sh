#!/usr/bin/env bash
set -euo pipefail

usage() {
    echo "Usage: $0 <compiled-binary> <version> <arch> <output-dir> [--dmg]" >&2
    echo "  arch: arm64 or x86_64" >&2
}

if [[ $# -lt 4 || $# -gt 5 ]]; then
    usage
    exit 2
fi

binary=$1
version=$2
arch=$3
output_dir=$4
make_dmg=${5:-}

if [[ ! -f "$binary" || ! -x "$binary" ]]; then
    echo "Compiled binary must exist and be executable: $binary" >&2
    exit 1
fi
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([.-][A-Za-z0-9.-]+)?$ ]]; then
    echo "Version must be a semantic version (for example 0.3.0): $version" >&2
    exit 1
fi
case "$arch" in
    arm64|x86_64) ;;
    *) echo "Unsupported macOS architecture: $arch (expected arm64 or x86_64)" >&2; exit 1 ;;
esac
if [[ -n "$make_dmg" && "$make_dmg" != "--dmg" ]]; then
    usage
    exit 2
fi

script_dir=$(cd -- "$(dirname -- "$0")" && pwd)
repo_root=$(cd -- "$script_dir/../.." && pwd)
icon="$repo_root/assets/icon.icns"
if [[ ! -f "$icon" ]]; then
    echo "Missing application icon: $icon" >&2
    exit 1
fi
if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "macOS packaging requires macOS tools (codesign; and hdiutil for --dmg)." >&2
    exit 1
fi

mkdir -p "$output_dir"
output_dir=$(cd -- "$output_dir" && pwd)
app="$output_dir/grunt-bone-rs.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$binary" "$app/Contents/MacOS/grunt-bone-rs"
install -m 644 "$icon" "$app/Contents/Resources/icon.icns"
install -m 644 "$repo_root/LICENSE-MIT" "$repo_root/LICENSE-APACHE" "$app/Contents/Resources/"

minimum_macos=12.0
if [[ "$arch" == "x86_64" ]]; then
    # Microsoft's Intel ONNX Runtime library targets macOS 13.4.
    minimum_macos=13.4
    lib_dir=${ORT_LIB_LOCATION:?Set ORT_LIB_LOCATION to the Intel ONNX Runtime lib directory}
    runtime_id=$(otool -D "$lib_dir/libonnxruntime.dylib" | sed -n '2p')
    if [[ "$runtime_id" != @rpath/libonnxruntime.*.dylib ]]; then
        echo "Unexpected ONNX Runtime install name: $runtime_id" >&2
        exit 1
    fi
    mkdir -p "$app/Contents/Frameworks"
    framework="$app/Contents/Frameworks/${runtime_id##*/}"
    install -m 755 "$lib_dir/libonnxruntime.dylib" "$framework"
    install -m 644 "$lib_dir/../LICENSE" "$app/Contents/Resources/LICENSE-ONNXRUNTIME"
    install -m 644 "$lib_dir/../ThirdPartyNotices.txt" "$app/Contents/Resources/ThirdPartyNotices-ONNXRUNTIME.txt"
    codesign --force --sign - "$framework"
fi

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleExecutable</key><string>grunt-bone-rs</string>
    <key>CFBundleIdentifier</key><string>io.github.automataia.grunt-bone-rs</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Grunt Bone</string>
    <key>CFBundleDisplayName</key><string>Grunt Bone</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>CFBundleIconFile</key><string>icon</string>
    <key>LSMinimumSystemVersion</key><string>$minimum_macos</string>
    <key>LSUIElement</key><true/>
    <key>NSMicrophoneUsageDescription</key>
    <string>Grunt Bone uses the microphone while dictation is active.</string>
</dict>
</plist>
PLIST

# Ad-hoc signing makes the app bundle internally consistent without a developer identity.
codesign --force --deep --sign - "$app"

if [[ "$make_dmg" == "--dmg" ]]; then
    dmg="$output_dir/grunt-bone-rs-$version-$arch.dmg"
    staging=$(mktemp -d "$output_dir/.grunt-bone-dmg.XXXXXX")
    trap 'rm -rf "$staging"' EXIT
    cp -R "$app" "$staging/grunt-bone-rs.app"
    ln -s /Applications "$staging/Applications"
    hdiutil create -quiet -volname "Grunt Bone $version" -srcfolder "$staging" \
        -ov -format UDZO "$dmg"
    echo "Created $dmg"
fi

echo "Created $app ($arch)"
