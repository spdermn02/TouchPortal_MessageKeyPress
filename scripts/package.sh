#!/usr/bin/env bash
# Usage: scripts/package.sh <win|mac|linux> <path-to-binary> <out-dir>
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: $0 <win|mac|linux> <path-to-binary> <out-dir>" >&2
  exit 2
fi
platform=$1
binary=$2
out_dir=$3

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

if command -v python3 >/dev/null 2>&1; then
  py=python3
elif command -v python >/dev/null 2>&1; then
  py=python
else
  echo "python3 or python is required" >&2
  exit 1
fi

case "$platform" in
  win)
    suffix=Win
    bin_name=touchportal_messagekeypress.exe
    start_cmd='"\"%TP_PLUGIN_FOLDER%TPMessageKeyPress\\touchportal_messagekeypress.exe\""'
    ;;
  mac|linux)
    if [ "$platform" = mac ]; then suffix=Mac; else suffix=Linux; fi
    bin_name=touchportal_messagekeypress
    start_cmd='"sh \"%TP_PLUGIN_FOLDER%TPMessageKeyPress/start.sh\""'
    ;;
  *)
    echo "unknown platform: $platform (expected win|mac|linux)" >&2
    exit 2
    ;;
esac

[ -f "$binary" ] || { echo "binary not found: $binary" >&2; exit 1; }

version=$(sed -n 's/^version *= *"\([0-9]*\.[0-9]*\.[0-9]*\)".*/\1/p' "$root/Cargo.toml" | head -n1)
[ -n "$version" ] || { echo "could not read version from Cargo.toml" >&2; exit 1; }
IFS=. read -r major minor patch <<EOF2
$version
EOF2
version_code=$((major * 1000 + minor * 100 + patch))

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/TPMessageKeyPress"
mkdir -p "$pkg"

VERSION=$version VERSION_CODE=$version_code START_CMD=$start_cmd \
  "$py" -I -c '
import os, sys
t = open(sys.argv[1], encoding="utf-8").read()
for k in ("VERSION_CODE", "VERSION", "START_CMD"):
    t = t.replace("{{" + k + "}}", os.environ[k])
open(sys.argv[2], "w", encoding="utf-8", newline="\n").write(t)
' "$root/package/entry.tp.template" "$pkg/entry.tp"

"$py" -c 'import json,sys; json.load(open(sys.argv[1]))' "$pkg/entry.tp"

cp "$root/package/tp-message-keypress.png" "$pkg/"
cp "$binary" "$pkg/$bin_name"
if [ "$platform" != win ]; then
  cp "$root/package/start.sh" "$pkg/start.sh"
  chmod +x "$pkg/start.sh" "$pkg/$bin_name"
fi

mkdir -p "$out_dir"
out_dir=$(cd "$out_dir" && pwd)
out="$out_dir/TPMessageKeyPress-$suffix.tpp"
rm -f "$out"
(cd "$stage" && "$py" -m zipfile -c "$out" TPMessageKeyPress)
echo "wrote $out"
