#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
test "$#" -eq 7 || {
    echo "usage: test_release.sh <folder> <arch> <images> <serial> <version> <program> <target>" >&2
    exit 2
}
folder=$1
arch=$2
images=$3
serial=$4
version=$5
program=$6
target=$7

case "$target" in
    *windows*) suffix=.exe ;;
    *) suffix="" ;;
esac
rm -rf "$folder"
"$root/scripts/test_home.sh" "$folder/home" "$arch" "$images"
parts="$folder/home/images"
for name in gateway desktop; do
    cp "$images/$name.cmdline" "$parts/"
done
if [ "$serial" != 1 ]; then
    printf 'release %s' "$serial" >>"$parts/gateway.initrd"
fi
cp "$program" "$parts/mayfly-$target$suffix"
python3 "$root/scripts/make_manifest.py" "$parts" "$arch" "$serial" "$version"
rm "$parts/gateway.cmdline" "$parts/desktop.cmdline"
"$root/scripts/sign_manifest.sh" "$parts/manifest.json" "$root/out/test-key" >/dev/null 2>&1
mkdir -p "$folder/latest/download" "$folder/download/v$version"
for file in "$parts"/*; do
    name="$arch-$(basename "$file")"
    case "$name" in
        *manifest*) mv "$file" "$folder/latest/download/$name" ;;
        *) mv "$file" "$folder/download/v$version/$name" ;;
    esac
done
rm -r "${folder:?}/home"
