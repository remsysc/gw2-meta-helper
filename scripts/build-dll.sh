#!/usr/bin/env bash
set -euo pipefail

TARGET="x86_64-pc-windows-msvc"

if command -v cargo-xwin >/dev/null 2>&1; then
    cargo xwin build --release -p gw2-meta-helper-addon --target "$TARGET"
    echo "Built: target/$TARGET/release/gw2_meta_helper.dll"
    exit 0
fi

echo "cargo-xwin is not installed."
echo "Install Windows cross-build tools once on Linux:"
echo "  rustup target add $TARGET"
echo "  cargo install --locked cargo-xwin"
echo "Then run: ./scripts/build-dll.sh"
exit 1
