#!/bin/sh
set -eu

test "$#" -eq 2 || {
    echo "usage: sign_manifest.sh <manifest.json> <private-key>" >&2
    exit 2
}
rm -f "$1.sig"
ssh-keygen -q -Y sign -f "$2" -n mayfly-release "$1"
