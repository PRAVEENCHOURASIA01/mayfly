#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
test "$#" = 1 || {
    echo "usage: verify_release.sh <version>" >&2
    exit 2
}
repository=PRAVEENCHOURASIA01/mayfly
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT

gh release download "v$1" --repo "$repository" --dir "$folder"
cd "$folder"
printf 'mayfly-release %s\n' "$(cut -d ' ' -f 1,2 "$root/keys/release.pub")" >signers
for name in SHA256SUMS arm64-manifest.json x86-64-manifest.json; do
    ssh-keygen -Y verify -f signers -I mayfly-release -n mayfly-release -s "$name.sig" <"$name"
done
if command -v sha256sum >/dev/null 2>&1; then
    sha256sum --check --strict SHA256SUMS
else
    shasum -a 256 --check --strict SHA256SUMS
fi
listed=$(wc -l <SHA256SUMS)
for name in *; do
    case "$name" in
        signers | SHA256SUMS | *.sig) ;;
        *)
            grep -q "  $name\$" SHA256SUMS || {
                echo "FAIL  $name is not in SHA256SUMS" >&2
                exit 1
            }
            gh attestation verify "$name" --repo "$repository" >/dev/null
            echo "PASS  $name was built by this repository's workflow"
            ;;
    esac
done
echo "PASS  $((listed)) files match their hashes, signatures and attestations"
