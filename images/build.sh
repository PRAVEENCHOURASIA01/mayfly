#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(dirname -- "$here")
image=$1
arch=$2
mkosi=${MKOSI:-mkosi}
work="$root/out/build/$arch/$image"
cache="$root/out/mkosi-cache/$arch/$image"
finished="$root/out/images/$arch"

rm -rf "$work"
mkdir -p "$work" "$cache" "$finished"
cp -R "$here/repart" "$work/repart"
if test -n "${MAYFLY_QUICK_IMAGE:-}"; then
    sed -i s/^CompressionLevel=.*/CompressionLevel=1/ "$work/repart/00-root.conf"
fi

"$mkosi" --directory "$here/$image" --architecture "$arch" \
    --repart-directory "$work/repart" \
    --extra-tree "$root/out/stage/$arch/$image.tar" \
    --output-directory "$work" \
    --cache-directory "$cache" \
    --force build

printf 'roothash=%s %s\n' "$(cat "$work/$image.roothash")" "$(cat "$here/$image/command-line")" >"$work/$image.cmdline"
for part in raw vmlinuz initrd cmdline manifest; do
    mv -f "$work/$image.$part" "$finished/$image.$part"
done
if test "$image" = desktop; then
    cp "$root/out/stage/$arch/browser.digest" "$finished/browser.digest"
fi
