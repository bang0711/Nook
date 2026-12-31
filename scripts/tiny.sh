#!/bin/sh
# Smallest Nook build: nightly rebuilds std with our size settings, and panics abort with no message.
# One-time setup: rustup toolchain install nightly --component rust-src
# Windows (PowerShell): $env:RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none"; cargo +nightly build --profile dist -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size --target x86_64-pc-windows-msvc
set -e
cd "$(dirname "$0")/.." # run from the project root, wherever this is called from
TARGET=$(rustc +nightly -vV | sed -n 's/^host: //p')
RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none" \
  cargo +nightly build --profile dist -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size --target "$TARGET" --target-dir target/tiny
ls -l "target/tiny/$TARGET/dist/nook"
