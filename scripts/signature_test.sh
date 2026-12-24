#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
signed="$root/out/signed"

case "$(uname -s)" in
    Darwin) clone="cp -c" ;;
    *) clone="cp --reflink=auto" ;;
esac

trap 'rm -rf "$signed"' EXIT
rm -rf "$signed"
mkdir -p "$signed/release"
for name in gateway desktop; do
    for part in raw vmlinuz initrd cmdline; do
        $clone "$images/$name.$part" "$signed/release/"
    done
done
ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$signed/key"
python3 "$root/scripts/make_manifest.py" "$signed/release" "$arch" 2026122401 0.1.0-test
rm -f "$signed/release/gateway.cmdline" "$signed/release/desktop.cmdline"
"$root/scripts/sign_manifest.sh" "$signed/release/manifest.json" "$signed/key"
"$root/target/debug/examples/vmtests" signatures "$signed/release" "$signed/key.pub" "$arch"
