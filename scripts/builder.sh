#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
home="$root/out/builder"
port=22022
key="$home/ssh"

remote() {
    ssh -q -i "$key" -p "$port" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=10 -o ConnectionAttempts=3 builder@127.0.0.1 "$@"
}

prepare() {
    test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C mayfly-builder -f "$key"
    test -f "$home/disk.qcow2" || qemu-img create -q -f qcow2 -b base.qcow2 -F qcow2 "$home/disk.qcow2" 40G
    test -f "$home/vars.fd" || cp "$(brew --prefix)/share/qemu/edk2-aarch64-vars.fd" "$home/vars.fd"
    if ! test -f "$home/seed.iso"; then
        mkdir -p "$home/seed"
        printf 'instance-id: mayfly-builder\nlocal-hostname: builder\n' >"$home/seed/meta-data"
        cat >"$home/seed/user-data" <<SEED
#cloud-config
users:
  - name: builder
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys:
      - $(cat "$key.pub")
package_update: true
packages: [git, python3, systemd-container, systemd-repart, debian-archive-keyring, erofs-utils, cryptsetup-bin, rsync, uidmap, zstd, bubblewrap, apt-utils, cpio, kmod]
SEED
        hdiutil makehybrid -quiet -iso -joliet -default-volume-name cidata -o "$home/seed.iso" "$home/seed"
    fi
}

case "${1:-}" in
    start)
        prepare
        exec qemu-system-aarch64 -name mayfly-builder -machine virt,gic-version=max -accel hvf -cpu host \
            -smp 6 -m 6G -nodefaults -display none -monitor none -serial "file:$home/console.log" \
            -run-with exit-with-parent=on \
            -drive "if=pflash,format=raw,readonly=on,file=$(brew --prefix)/share/qemu/edk2-aarch64-code.fd" \
            -drive "if=pflash,format=raw,file=$home/vars.fd" \
            -drive "if=virtio,format=qcow2,file=$home/disk.qcow2,discard=unmap" \
            -drive "if=virtio,format=raw,readonly=on,file=$home/seed.iso" \
            -netdev "user,id=net,hostfwd=tcp:127.0.0.1:$port-:22" -device virtio-net-pci,netdev=net \
            -device virtio-rng-pci
        ;;
    wait)
        tries=0
        until remote cloud-init status --wait >/dev/null 2>&1; do
            tries=$((tries + 1))
            test "$tries" -lt 40 || exit 1
            sleep 3
        done
        remote cloud-init status
        ;;
    run)
        shift
        remote "$@"
        ;;
    push)
        rsync -a --delete --exclude /out --exclude /target --exclude /.git --exclude 'mkosi.tools*' --exclude .DS_Store -e "ssh -q -i $key -p $port -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null" "$root/" builder@127.0.0.1:mayfly/
        ;;
    push-stage)
        remote "mkdir -p mayfly/out/stage/$2"
        rsync -a --delete --include '*.tar' --include browser.digest --exclude '*' -e "ssh -q -i $key -p $port -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null" "$root/out/stage/$2/" "builder@127.0.0.1:mayfly/out/stage/$2/"
        ;;
    pull)
        rsync -a -e "ssh -q -i $key -p $port -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null" "builder@127.0.0.1:$2" "$3"
        ;;
    stop)
        remote sudo poweroff || true
        ;;
    *)
        echo "usage: builder.sh start|wait|run|push|push-stage|pull|stop" >&2
        exit 2
        ;;
esac
