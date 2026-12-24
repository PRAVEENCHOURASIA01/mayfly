#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(dirname -- "$here")
image=$1
arch=$2
mkosi=${MKOSI:-mkosi}

"$mkosi" --directory "$here/$image" --architecture "$arch" \
    --extra-tree "$root/out/stage/$arch/$image.tar" \
    --output-directory "$root/out/images/$arch" \
    --cache-directory "$root/out/mkosi-cache/$arch" \
    --force build

output="$root/out/images/$arch/$image"
printf 'roothash=%s %s\n' "$(cat "$output.roothash")" "$(cat "$here/$image/command-line")" >"$output.cmdline"
