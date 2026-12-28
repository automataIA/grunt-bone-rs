#!/usr/bin/env bash
set -euo pipefail

version=1.23.2
runtime="onnxruntime-osx-x86_64-$version"
archive="$RUNNER_TEMP/$runtime.tgz"
sha256=d10359e16347b57d9959f7e80a225a5b4a66ed7d7e007274a15cae86836485a6

curl --fail --location --retry 3 --silent --show-error \
    "https://github.com/microsoft/onnxruntime/releases/download/v$version/$runtime.tgz" \
    --output "$archive"
echo "$sha256  $archive" | shasum -a 256 -c -
tar -xzf "$archive" -C "$RUNNER_TEMP"

{
    echo "ORT_LIB_LOCATION=$RUNNER_TEMP/$runtime/lib"
    echo "ORT_PREFER_DYNAMIC_LINK=1"
    echo "RUSTFLAGS=-C link-arg=-Wl,-rpath,@loader_path/../Frameworks"
} >> "$GITHUB_ENV"
