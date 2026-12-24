#!/bin/sh
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
root=$(dirname -- "$here")
. "$here/versions"

case "${1:-}" in
    arm64) upstream=aarch64 target=aarch64-unknown-linux-musl ;;
    x86-64) upstream=x86_64 target=x86_64-unknown-linux-musl ;;
    lists) upstream=x86_64 target=none ;;
    *)
        echo "usage: stage.sh arm64|x86-64|lists" >&2
        exit 2
        ;;
esac
arch=$1
cache="$root/out/cache"
stage="$root/out/stage/$arch"
gateway="$stage/gateway"
desktop="$stage/desktop"
guest="${MAYFLY_GUEST:-$root/target/$target/release/mayfly-guest}"
keys=$(mktemp -d)
trap 'rm -rf "$keys"' EXIT
chmod 700 "$keys"
mkdir -p "$cache"

gpg --homedir "$keys" --batch --quiet --import "$here/keys/torbrowser.asc" 2>/dev/null

signed_by_tor_browser_team() {
    gpg --homedir "$keys" --batch --status-fd 1 --verify "$1.asc" "$1" 2>/dev/null |
        grep -Eq "^\[GNUPG:\] VALIDSIG .* $TOR_BROWSER_FINGERPRINT\$"
}

fetch_signed() {
    if test -f "$cache/$1" && test -f "$cache/$1.asc" && signed_by_tor_browser_team "$cache/$1"; then
        return
    fi
    for name in "$1" "$1.asc"; do
        curl -fsSL --retry 3 --max-time 600 -o "$cache/$name" \
            "https://dist.torproject.org/torbrowser/$TOR_BROWSER_VERSION/$name"
    done
    signed_by_tor_browser_team "$cache/$1" || {
        rm -f "$cache/$1" "$cache/$1.asc"
        echo "the signature on $1 is not valid" >&2
        exit 1
    }
}

bundle="tor-expert-bundle-linux-$upstream-$TOR_BROWSER_VERSION.tar.gz"
fetch_signed "$bundle"
if test "$arch" = lists; then
    mkdir -p "$stage"
    tar -xzOf "$cache/$bundle" tor/pluggable_transports/pt_config.json >"$stage/pt_config.json"
    exit
fi
test -x "$guest" || {
    echo "build mayfly-guest for $target first" >&2
    exit 1
}

rm -rf "$gateway"
mkdir -p "$gateway/usr/lib/mayfly"
tar -xzf "$cache/$bundle" -C "$gateway/usr/lib/mayfly" tor data/geoip data/geoip6
mv "$gateway/usr/lib/mayfly/data/geoip" "$gateway/usr/lib/mayfly/data/geoip6" "$gateway/usr/lib/mayfly/"
rmdir "$gateway/usr/lib/mayfly/data"
install -m 755 "$guest" "$gateway/usr/lib/mayfly/mayfly-guest"
python3 "$here/pack.py" "$stage/gateway.tar" "$here/common/tree" "$here/gateway/tree" "$gateway"

browser="tor-browser-linux-$upstream-$TOR_BROWSER_VERSION.tar.xz"
fetch_signed "$browser"
rm -rf "$desktop"
mkdir -p "$desktop/opt" "$desktop/usr/lib/mayfly" "$desktop/etc/skel/Downloads" "$desktop/etc/skel/Documents"
tar -xJf "$cache/$browser" -C "$desktop/opt"
install -m 755 "$guest" "$desktop/usr/lib/mayfly/mayfly-guest"
python3 "$here/digest.py" "$cache/$browser" >"$stage/browser.digest"
: >"$desktop/opt/tor-browser/Browser/is-packaged-app"
python3 "$here/pack.py" "$stage/desktop.tar" "$here/common/tree" "$here/desktop/tree" "$desktop"
ls -l "$stage/gateway.tar" "$stage/desktop.tar"
