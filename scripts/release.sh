#!/bin/sh
# Builds every Nook artifact this machine can make into ./release:
#   nook-linux-x86_64, nook_<version>_amd64.deb, nook_<version>_x86_64.AppImage   (Linux)
#   nook-windows-x86_64.exe, Nook_<version>_x64-setup.exe                          (Windows, from WSL)
# macOS: on a Mac it runs scripts/macos.sh instead; elsewhere it downloads the .dmg and binaries from the
# latest successful GitHub Actions run of this branch (needs `gh auth login`).
# Everything is the smallest build (scripts/tiny.sh), so this needs nightly Rust with rust-src
# (`rustup toolchain install nightly --component rust-src`, on the Windows side too).
# Needs: cargo-packager (`cargo install cargo-packager --locked`), and for the Windows setup .exe the same on the
# Windows side (`cargo.exe install cargo-packager --locked`). Pieces whose tools are missing are skipped.
set -e
cd "$(dirname "$0")/.." # run from the project root, wherever this is called from
OUT=release
WINDOWS=x86_64-pc-windows-msvc
WIN_CARGO="${CARGO_EXE:-/mnt/c/Users/$USER/.cargo/bin/cargo.exe}"
rm -rf "$OUT" target/packages
[ "$(uname)" = Darwin ] && exec scripts/macos.sh
mkdir -p "$OUT"

echo "== Linux"
LINUX=$(rustc +nightly -vV | sed -n 's/^host: //p')
scripts/tiny.sh
cp "target/tiny/$LINUX/dist/nook" "$OUT/nook-linux-x86_64"
if command -v cargo-packager >/dev/null; then
  # cargo-packager saves its AppImage launcher as mode 764, which appimagetool rejects: fetch it ourselves first.
  APPRUN="${XDG_CACHE_HOME:-$HOME/.cache}/.cargo-packager/AppImage/AppRun-x86_64"
  [ -f "$APPRUN" ] || { mkdir -p "$(dirname "$APPRUN")"; curl -fsSL -o "$APPRUN" https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64; }
  chmod 755 "$APPRUN"
  CARGO_TARGET_DIR=target/tiny cargo packager --profile dist --target "$LINUX" --formats deb,appimage
  cp target/packages/*.deb target/packages/*.AppImage "$OUT/"
else
  echo "skipped .deb and AppImage: cargo-packager isn't installed"
fi

if [ -x "$WIN_CARGO" ]; then
  echo "== Windows"
  scripts/windows.sh tiny
  cp target/tiny/$WINDOWS/dist/nook.exe "$OUT/nook-windows-x86_64.exe"
  if [ -x "$(dirname "$WIN_CARGO")/cargo-packager.exe" ]; then
    scripts/windows.sh setup
    cp target/packages/*-setup.exe "$OUT/"
  else
    echo "skipped the Windows setup .exe: cargo-packager isn't installed on the Windows side"
  fi
else
  echo "skipped Windows: no Windows cargo at $WIN_CARGO"
fi

# macOS can't be built here (Apple's SDK only runs on Macs): fetch it from this branch's last green CI run.
echo "== macOS (from GitHub Actions)"
BRANCH=$(git branch --show-current 2>/dev/null || true)
RUN=""
if command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
  RUN=$(gh run list --workflow build.yml --branch "$BRANCH" --status success --limit 1 --json databaseId -q '.[0].databaseId' 2>/dev/null || true)
fi
if [ -n "$RUN" ]; then
  TMP=$(mktemp -d)
  for name in arm64 x86_64; do
    gh run download "$RUN" -n "nook-macos-$name" -D "$TMP/$name" # artifacts both hold a file named "nook"
    cp "$TMP/$name/nook" "$OUT/nook-macos-$name"
    gh run download "$RUN" -n "nook-macos-$name-installers" -D "$TMP/$name-installers"
    cp "$TMP/$name-installers"/*.dmg "$OUT/"
  done
  rm -rf "$TMP"
  echo "macOS files from CI run $RUN"
else
  echo "skipped macOS: needs gh logged in (gh auth login) and a successful Build run on branch '$BRANCH'"
fi

chmod +x "$OUT"/*
echo "== $OUT/"
ls -l "$OUT"
