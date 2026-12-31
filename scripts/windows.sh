#!/bin/sh
# Builds the Windows exe from WSL with the Windows Rust toolchain, straight from this folder.
#   scripts/windows.sh       -> target/x86_64-pc-windows-msvc/dist/nook.exe (small, ~25 s after a change)
#   scripts/windows.sh fast  -> target/x86_64-pc-windows-msvc/release/nook.exe (bigger, ~8 s: for trying changes)
#   scripts/windows.sh tiny  -> target/tiny/x86_64-pc-windows-msvc/dist/nook.exe (nightly, see scripts/tiny.sh)
# The build folder lives on C: (%LOCALAPPDATA%\nook-target): Windows cargo writing into WSL's disk is ~40% slower.
# The exe is copied back here, to the same place as before.
set -e
cd "$(dirname "$0")/.." # run from the project root, wherever this is called from
CARGO="${CARGO_EXE:-/mnt/c/Users/$USER/.cargo/bin/cargo.exe}"
TARGET=x86_64-pc-windows-msvc
OUT="/mnt/c/Users/$USER/AppData/Local/nook-target"
mkdir -p "$OUT"
case "$1" in
  tiny)
    export WSLENV=RUSTFLAGS/w RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none"
    "$CARGO" +nightly build --profile dist -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size --target $TARGET --target-dir "$(wslpath -w "$OUT/tiny")"
    BUILT="$OUT/tiny/$TARGET/dist/nook.exe" EXE=target/tiny/$TARGET/dist/nook.exe ;;
  setup) # the installer of the tiny build, into target/packages (used by scripts/release.sh; needs cargo-packager.exe)
    WSLENV="CARGO_TARGET_DIR/p${WSLENV:+:$WSLENV}" CARGO_TARGET_DIR="$OUT/tiny" "$CARGO" packager --profile dist --target $TARGET --formats nsis
    ls -l target/packages/*-setup.exe
    exit ;;
  fast)
    "$CARGO" build --release --target $TARGET --target-dir "$(wslpath -w "$OUT")"
    BUILT="$OUT/$TARGET/release/nook.exe" EXE=target/$TARGET/release/nook.exe ;;
  *)
    "$CARGO" build --profile dist --target $TARGET --target-dir "$(wslpath -w "$OUT")"
    BUILT="$OUT/$TARGET/dist/nook.exe" EXE=target/$TARGET/dist/nook.exe ;;
esac
mkdir -p "$(dirname "$EXE")"
cp "$BUILT" "$EXE"
chmod +x "$EXE" # Windows-built files lack the Linux execute bit; this lets ./nook.exe run from WSL too
ls -l "$EXE"
