#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
test "$#" -ge 1 || {
    echo "usage: test_home.sh <folder> [arch] [images]" >&2
    exit 2
}
home=$1
arch=${2:-arm64}
images=${3:-$root/out/images/$arch}
key="$root/out/test-key"

case "$(uname -s)" in
    Darwin) clone="cp -c" ;;
    *) clone="cp --reflink=auto" ;;
esac

test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$key"
rm -rf "$home/images"
mkdir -p "$home/images"
for name in gateway desktop; do
    for part in raw vmlinuz initrd cmdline; do
        $clone "$images/$name.$part" "$home/images/"
    done
done
python3 "$root/scripts/make_manifest.py" "$home/images" "$arch" 2026122401 0.1.0-test
rm -f "$home/images/gateway.cmdline" "$home/images/desktop.cmdline"
"$root/scripts/sign_manifest.sh" "$home/images/manifest.json" "$key"
