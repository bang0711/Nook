#!/bin/sh
# Builds the Windows exe from WSL with the Windows Rust toolchain, straight from this folder.
#   scripts/windows.sh       -> target/x86_64-pc-windows-msvc/dist/nook.exe (small, ~25 s after a change)
#   scripts/windows.sh fast  -> target/x86_64-pc-windows-msvc/release/nook.exe (bigger, ~8 s: for trying changes)
#   scripts/windows.sh tiny  -> target/tiny/x86_64-pc-windows-msvc/dist/nook.exe (nightly, see scripts/tiny.sh)
#   scripts/windows.sh setup -> target/packages/nook_<version>_x64-setup.exe, the installer of that tiny build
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
  setup) # the installer (setup/) of the tiny build, into target/packages: run `tiny` first
    VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
    export NOOK_EXE="$PWD"/target/tiny/$TARGET/dist/nook.exe WSLENV=NOOK_EXE/p:RUSTFLAGS/w RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none"
    "$CARGO" +nightly build --locked --manifest-path setup/Cargo.toml --profile dist -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size --target $TARGET --target-dir "$(wslpath -w "$OUT/setup")"
    BUILT="$OUT/setup/$TARGET/dist/nook-setup.exe" EXE=target/packages/nook_${VERSION}_x64-setup.exe ;;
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
