#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
case "${1:-$(uname -m)}" in
    arm64 | aarch64)
        arch=arm64
        kernel_hash=cc33e288505c3271539beab498aeb4f25e27b8f7c0c49ddb6c506b6d3c50c22f
        busybox_hash=c833be48abfa16bc19c4966ec93e289ff1ce5d2f1476cad3a57bd105378cd15c
        ;;
    amd64 | x86_64)
        arch=amd64
        kernel_hash=e9893e5295d0549b8852611f12a4b8b5f6cc4b8128dcc2086b9847793b904ab7
        busybox_hash=598a3fd92bdafc34cd81196b2952ad36e910e47a4ecf162f8ce5e8e262598e53
        ;;
    *)
        echo "usage: build_testkit.sh [arm64|amd64]" >&2
        exit 2
        ;;
esac
release=6.12.117+deb13-cloud-$arch
kernel_path="pool/main/l/linux-signed-$arch/linux-image-${release}_6.12.117-1_$arch.deb"
busybox_path="pool/main/b/busybox/busybox-static_1.37.0-6+b9_$arch.deb"
cache="$root/out/cache"
kit="$root/out/testkit-$arch"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$cache" "$kit" "$stage/kernel" "$stage/busybox" "$stage/initrd/bin" "$stage/initrd/modules"

matches() {
    test -f "$1" && test "$(openssl dgst -sha256 -r "$1" | cut -d' ' -f1)" = "$2"
}

fetch() {
    if matches "$1" "$3"; then
        return
    fi
    for mirror in https://deb.debian.org/debian https://snapshot.debian.org/archive/debian/20261224T000000Z; do
        if curl -fsSL --max-time 180 -o "$1.part" "$mirror/$2" && matches "$1.part" "$3"; then
            mv "$1.part" "$1"
            return
        fi
    done
    echo "could not download a verified copy of $2" >&2
    return 1
}

unpack() {
    bsdtar -xOf "$1" 'data.tar*' | bsdtar -xf - -C "$2"
}

fetch "$cache/kernel-$arch.deb" "$kernel_path" "$kernel_hash" &
kernel_job=$!
fetch "$cache/busybox-$arch.deb" "$busybox_path" "$busybox_hash" &
busybox_job=$!
wait "$kernel_job"
wait "$busybox_job"
unpack "$cache/kernel-$arch.deb" "$stage/kernel"
unpack "$cache/busybox-$arch.deb" "$stage/busybox"

modules="$stage/kernel/usr/lib/modules/$release/kernel"
for module in net/core/failover drivers/net/net_failover drivers/net/virtio_net; do
    xz -dc "$modules/$module.ko.xz" >"$stage/initrd/modules/$(basename "$module").ko"
done
cp "$stage/busybox/usr/bin/busybox" "$stage/initrd/bin/busybox"
cp "$root/testkit/init" "$root/testkit/gateway" "$root/testkit/desktop" "$root/testkit/shell" "$stage/initrd/"
chmod 755 "$stage/initrd/init" "$stage/initrd/bin/busybox"
(cd "$stage/initrd" && find . | LC_ALL=C sort | bsdtar --format newc --uid 0 --gid 0 -cnf - -T -) | gzip -9n >"$kit/initrd"
cp "$stage/kernel/boot/vmlinuz-$release" "$kit/kernel"
echo "$kit"
