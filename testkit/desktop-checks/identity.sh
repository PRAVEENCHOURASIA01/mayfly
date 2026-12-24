#!/bin/sh
say() {
    printf 'KIT identity %s %s\n' "$1" "$2"
}

say hostname "$(cat /proc/sys/kernel/hostname)"
say user "$(getent passwd 1000)"
say zone "$(date +%Z%z) $(readlink /etc/localtime)"
say locale "$(tr '\n' ' ' </etc/locale.conf)"
say machine-id "$(cat /etc/machine-id)"
say cards "$(cat /sys/class/net/*/address | tr '\n' ' ')"
say product "$(cat /sys/class/dmi/id/product_uuid /sys/class/dmi/id/product_serial 2>/dev/null | tr '\n' ' ')"
say kernel "$(uname -srvm)"
say root-hash "$(tr ' ' '\n' </proc/cmdline | grep ^roothash)"
say screen "$(runuser -u user -- env XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 wlr-randr | awk '/ px/ { if (/current/) print "uses", $1; next } { $1 = $1; print }' | tr '\n' ' ')"
say home "$(find /home/user -xdev -not -path '*/.cache/*' -printf '%P\n' | sort | sha256sum | cut -c1-16)"
