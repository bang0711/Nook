#!/bin/sh
# Nook 2.1.0 to 2.4.0 only take an update signed with this key; later ones don't look. Signs the programs of a release,
# each into <file>.minisig: scripts/sign.sh <version> <file>...
# The release workflow runs it. Needs minisign, and the secret key in $MINISIGN_KEY (the key file's text);
# without the key it does nothing, and those old versions have to be updated by hand.
set -eu
version=$1
shift
[ -n "${MINISIGN_KEY:-}" ] || { echo "::notice::No MINISIGN_KEY: not signed, so Nook 2.1.0 to 2.4.0 can't update to this by themselves"; exit 0; }
command -v minisign >/dev/null || { sudo apt-get update && sudo apt-get install -y minisign; }
public=RWTHlCKjjZo52htQq3VsBzV4o+FyX8Ju3eaasPqr8XCKK1j07Obmnv3Z
key=$(mktemp)
trap 'rm -f "$key"' EXIT
printf '%s\n' "$MINISIGN_KEY" > "$key"
for file in "$@"; do
  minisign -S -s "$key" -m "$file" -c "Nook" -t "nook $version $(basename "$file")"
  minisign -V -P "$public" -m "$file"
done
