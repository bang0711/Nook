#!/bin/sh
# Builds Nook for macOS into ./release (run this on a Mac):
#   nook-macos-arm64, nook-macos-x86_64      (the bare binaries)
#   Nook_<version>_<arch>.dmg, one per chip   (drag-to-Applications installers holding Nook.app)
# Needs: Xcode command line tools (`xcode-select --install`), and cargo-packager for the .dmg
# (`cargo install cargo-packager --locked`). Without it only the binaries are built.
# Unsigned: the first launch needs right-click → Open.
# The smallest build (as scripts/tiny.sh): needs nightly Rust with rust-src (`rustup toolchain install nightly --component rust-src`).
set -e
cd "$(dirname "$0")/.." # run from the project root, wherever this is called from
OUT=release
mkdir -p "$OUT"
for pair in aarch64-apple-darwin:arm64 x86_64-apple-darwin:x86_64; do
  target=${pair%%:*}
  name=${pair##*:}
  echo "== macOS $name"
  rustup target add "$target" >/dev/null # no-op once installed; Intel is cross-built on Apple Silicon and back
  RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none" cargo +nightly build --profile dist -Z build-std=std,panic_abort -Z build-std-features=optimize_for_size --target "$target"
  cp "target/$target/dist/nook" "$OUT/nook-macos-$name"
  if command -v cargo-packager >/dev/null; then
    rm -rf target/packages
    cargo packager --profile dist --target "$target" --formats app,dmg
    cp target/packages/*.dmg "$OUT/"
  else
    echo "skipped the .dmg: cargo-packager isn't installed"
  fi
done
echo "== $OUT/"
ls -l "$OUT"
