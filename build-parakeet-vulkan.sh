#!/usr/bin/env bash
# Parakeet ONNX su GPU via il Vulkan EP plugin (onnx-vulkan-rs).
# App completa (feature `ui`: tray/daemon) — al lancio usa la GPU senza
# env vars. load-dynamic: nessun download ORT, carica libonnxruntime.so a runtime.
#
# Pop OS 24.04 nativo, NVIDIA RTX 4070, driver Vulkan.
set -euo pipefail

ONNX_VULKAN="${ONNX_VULKAN:-$HOME/onnx-vulkan-rs}"
ORT_LIB="$ONNX_VULKAN/third_party/onnxruntime/linux-x64/lib"
EP_LIB="$ONNX_VULKAN/target/release/libonnxruntime_ep_vulkan.so"

# Verifica che onnx-vulkan-rs esista e abbia ORT scaricato
if [ ! -d "$ORT_LIB" ]; then
    echo "ERRORE: ORT non trovato in $ORT_LIB"
    echo "Esegui: cd $ONNX_VULKAN && ./scripts/fetch-deps.sh"
    exit 1
fi

# Build il Vulkan EP plugin se non esiste
if [ ! -f "$EP_LIB" ]; then
    echo "Building onnx-vulkan-rs Vulkan EP plugin..."
    cargo build --release -p vulkan-ep --manifest-path "$ONNX_VULKAN/Cargo.toml"
fi

# Build grunt-bone-rs con parakeet-vulkan
echo "Building grunt-bone-rs con --features parakeet-vulkan..."
cargo build --release --features parakeet-vulkan

# Copia le dipendenze runtime accanto al binario
DEST="target/release"
cp -v "$ORT_LIB/libonnxruntime.so.1.27.1" "$DEST/libonnxruntime.so"
cp -v "$EP_LIB" "$DEST/"

echo ""
echo "Built: $DEST/grunt-bone-rs"
echo "  con: libonnxruntime.so (ORT 1.27.1)"
echo "       libonnxruntime_ep_vulkan.so (onnx-vulkan-rs)"
echo ""
echo "Test: RUST_LOG=info $DEST/grunt-bone-rs transcribe bench/samples/*.wav"
