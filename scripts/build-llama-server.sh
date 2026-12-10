#!/usr/bin/env bash
# Builds llama-server (crates/core/vendor/llama.cpp, on transcribe.cpp's ggml) into target/llama-server-bin: the helper the
# Mac app bundles and core::models runs for on-device chat, search and read aloud (docs/adr/0001, 0010). Rebuilt only when
# the engine sources change.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=read-config.sh
source "$ROOT_DIR/scripts/read-config.sh"
DEPLOYMENT_TARGET="$(cargo_env MACOSX_DEPLOYMENT_TARGET)"
ENGINE="$ROOT_DIR/crates/core/vendor/llama.cpp"
OUT="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/llama-server-bin"
BIN="$OUT/llama-server-aarch64-apple-darwin"
BUILD="${CARGO_TARGET_DIR:-$ROOT_DIR/target}/llama-server"
STAMP="$OUT/llama-server.sources"

# The sources and this script (its flags) decide the build.
SOURCES_HASH="$DEPLOYMENT_TARGET-$(shasum "${BASH_SOURCE[0]}" | cut -d' ' -f1)-$(find -L "$ENGINE" -type f \( -name '*.c' -o -name '*.cpp' -o -name '*.h' -o -name '*.m' -o -name '*.metal' -o -name 'CMakeLists.txt' -o -name '*.cmake' \) -print0 | sort -z | xargs -0 shasum | shasum | cut -d' ' -f1)"
if [[ -x "$BIN" && "$(cat "$STAMP" 2>/dev/null || true)" == "$SOURCES_HASH" ]]; then
  exit 0
fi

echo "llama-server: building (first build takes a few minutes)"
cmake -S "$ENGINE" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_DEPLOYMENT_TARGET="$DEPLOYMENT_TARGET" -DBUILD_SHARED_LIBS=OFF \
  -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_TOOLS=ON -DLLAMA_BUILD_SERVER=ON -DLLAMA_BUILD_APP=OFF \
  -DLLAMA_OPENSSL=OFF -DLLAMA_USE_PREBUILT_UI=OFF -DLLAMA_BUILD_UI=OFF -DGGML_CCACHE=OFF -DGGML_OPENMP=OFF >/dev/null
cmake --build "$BUILD" --target llama-server -j "$(sysctl -n hw.ncpu)" >/dev/null

mkdir -p "$OUT"
cp "$BUILD/bin/llama-server" "$BIN"
# Only the system's own libraries: anything else (Homebrew's, say) isn't on another Mac.
FOREIGN="$(otool -L "$BIN" | tail -n +2 | awk '{print $1}' | grep -v -E '^(/System/Library/|/usr/lib/)' || true)"
[[ -z "$FOREIGN" ]] || { echo "llama-server: links libraries outside the system: $FOREIGN" >&2; exit 1; }
# The hardened runtime, which notarization requires; the app's build re-signs it with its identity and keeps the flag.
codesign --force --options runtime --sign - "$BIN"
echo "$SOURCES_HASH" > "$STAMP"
echo "llama-server: ready in $OUT"
