#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
test "$#" -ge 1 || {
    echo "usage: SIGNING_KEY=... SIGNING_PASSPHRASE=... sign_release.sh <release> [public-key]" >&2
    exit 2
}
release=$1
public=${2:-$root/keys/release.pub}
test -s "$public" || {
    echo "sign_release.sh: $public is empty. Run scripts/create_signing_key.sh first" >&2
    exit 1
}
: "${SIGNING_KEY:?is not set}" "${SIGNING_PASSPHRASE:?is not set}"

umask 077
private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
printf '%s\n' "$SIGNING_KEY" >"$private/key"
unset SIGNING_KEY
cat >"$private/answer" <<'TEXT'
#!/bin/sh
printf '%s\n' "$SIGNING_PASSPHRASE"
TEXT
chmod 700 "$private/answer"
printf 'mayfly-release %s\n' "$(cut -d ' ' -f 1,2 "$public")" >"$private/signers"

for name in arm64-manifest.json x86-64-manifest.json SHA256SUMS; do
    rm -f "$release/$name.sig"
    SSH_ASKPASS="$private/answer" SSH_ASKPASS_REQUIRE=force DISPLAY=none \
        ssh-keygen -q -Y sign -f "$private/key" -n mayfly-release "$release/$name" </dev/null
    ssh-keygen -Y verify -f "$private/signers" -I mayfly-release -n mayfly-release \
        -s "$release/$name.sig" <"$release/$name" >/dev/null || {
        rm -f "$release/$name.sig"
        echo "FAIL  $name: the signature does not match $public" >&2
        exit 1
    }
    chmod 644 "$release/$name.sig"
    echo "PASS  $name is signed, and the signature matches the public key"
done
