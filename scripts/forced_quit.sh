#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
log=$(mktemp)
"$root/target/debug/examples/vmtests" isolation "$root/out/testkit-${MAYFLY_KIT_ARCH:-arm64}" --hold >"$log" 2>&1 &
owner=$!
trap 'kill -9 $owner 2>/dev/null || true; rm -f "$log"' EXIT

tries=0
until grep -q '^holding' "$log"; do
    tries=$((tries + 1))
    if [ "$tries" -gt 600 ]; then
        echo "FAIL  the machines did not become ready"
        exit 1
    fi
    sleep 0.1
done

machines=$(sed -n 's/^processes //p' "$log")
for machine in $machines; do
    kill -0 "$machine" || { echo "FAIL  machine $machine was not running"; exit 1; }
done
kill -9 "$owner"

waited=0
while [ "$waited" -le 50 ]; do
    left=0
    for machine in $machines; do
        if kill -0 "$machine" 2>/dev/null; then
            left=$((left + 1))
        fi
    done
    if [ "$left" -eq 0 ]; then
        echo "PASS  both machines stopped within $((waited * 100)) ms of a forced quit"
        exit 0
    fi
    waited=$((waited + 1))
    sleep 0.1
done
echo "FAIL  $left machine(s) survived a forced quit for 5 s"
exit 1
