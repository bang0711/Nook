#!/bin/sh
# Signs the programs Nook updates itself with, each into <file>.minisig: scripts/sign.sh <version> <file>...
# The release workflow runs it. Needs minisign, and the secret key in $MINISIGN_KEY (the key file's text).
# Then checks them as Nook will, against the public key in src/update.rs.
set -eu
here=$(dirname "$0")
version=$1
shift
[ -n "${MINISIGN_KEY:-}" ] || { echo "MINISIGN_KEY isn't set: without signatures, no Nook would take this update" >&2; exit 1; }
command -v minisign >/dev/null || { sudo apt-get update && sudo apt-get install -y minisign; }
public=$(sed -n 's/^const KEY: &str = "\(.*\)";$/\1/p' "$here/../src/update.rs")
key=$(mktemp)
trap 'rm -f "$key"' EXIT
printf '%s\n' "$MINISIGN_KEY" > "$key"
for file in "$@"; do
  minisign -S -s "$key" -m "$file" -c "Nook" -t "nook $version $(basename "$file")"
  minisign -V -P "$public" -m "$file"
done
