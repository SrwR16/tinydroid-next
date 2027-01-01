#!/bin/bash
# release.sh <folder>: all files of a release, as docs/releases/v<version>.md lists them. The tools and the image have to be there (tools/dev/setup.sh), and Zig for the Windows version
# (tools/dev/zig.txt). It takes about ten minutes on four cores.
set -e
cd "$(dirname "$0")/.."; V=v$(sed -n 's/^version = "\(.*\)"/\1/p' host/Cargo.toml | head -1); mkdir -p "$1"; O=$(realpath "$1")
! ls "$O"/tinydroid-* > /dev/null 2>&1 || { echo "there are packages in $O already"; exit 1; }
bash tools/dev/java.sh
bash tools/dist.sh image "$O/tinydroid-$V-linux-x86_64.tar.xz"
bash tools/dist-win.sh image "$O/tinydroid-$V.zip"
unzip -p "$O/tinydroid-$V.zip" "tinydroid-windows/tinydroid-$V.exe" > "$O/tinydroid-$V.exe"
# program-only assets for the safe updater; they contain no storage or image
tar -xJf "$O/tinydroid-$V-linux-x86_64.tar.xz" -O tinydroid-linux-x86_64/tinydroid > "$O/tinydroid-$V-linux-x86_64"; chmod +x "$O/tinydroid-$V-linux-x86_64"
# the packages have these in them, the program alone does not
cp LICENSE "$O/LICENSE.txt"; cp NOTICE "$O/NOTICE.txt"
# optional Authenticode signing after packaging and before hashes/manifest
python3 tools/signwin.py "$O/tinydroid-$V.exe" "$O/tinydroid-$V.zip"
key="${TINYDROID_UPDATE_KEY:-}"
cleanup=""
if [ -z "$key" ] && [ -n "${TINYDROID_UPDATE_KEY_PEM:-}" ]; then
  cleanup=$(mktemp); trap 'rm -f "$cleanup"' EXIT; umask 077
  printf '%s\n' "$TINYDROID_UPDATE_KEY_PEM" > "$cleanup"; key="$cleanup"
fi
[ -n "$key" ] || { echo "TINYDROID_UPDATE_KEY (or TINYDROID_UPDATE_KEY_PEM) with the Ed25519 signing key is required" >&2; exit 1; }
python3 tools/mkupdate.py "$O" "$V" --key "$key" --image-version "${TINYDROID_IMAGE_VERSION:-1}"
cd "$O"; find . -maxdepth 1 -type f ! -name SHA256SUMS -printf '%f\n' | LC_ALL=C sort | xargs sha256sum > SHA256SUMS; cat SHA256SUMS
