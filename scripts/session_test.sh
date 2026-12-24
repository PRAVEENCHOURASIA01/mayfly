#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
what=${3:-all}
lanes=${MAYFLY_LANES:-4}
harness="$root/target/debug/examples/vmtests"
work="$root/out/sessions"
key="$root/out/test-key"

case "$what" in
    all | programs | commands | crashes | cycles) ;;
    *)
        echo "usage: session_test.sh [arch] [images] [all|programs|commands|crashes|cycles]" >&2
        exit 2
        ;;
esac

trap 'rm -rf "$work"/lane-*' EXIT
mkdir -p "$work"
test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$key"
running=""
homes=""
lane=1
while [ "$lane" -le "$lanes" ]; do
    "$root/scripts/test_home.sh" "$work/lane-$lane" "$arch" "$images" &
    running="$running $!"
    homes="$homes $work/lane-$lane"
    lane=$((lane + 1))
done
for process in $running; do
    wait "$process"
done

failed=0
report() {
    cat "$work/$1.txt"
    grep -q '^FAIL\|^vmtests:' "$work/$1.txt" && failed=1
    test "$2" = 0 || failed=1
}

if [ "$what" = all ] || [ "$what" = programs ] || [ "$what" = commands ]; then
    "$harness" commands "$work/lane-1" "$key.pub" >"$work/commands.txt" 2>&1 &
    commands=$!
fi
if [ "$what" = all ] || [ "$what" = programs ] || [ "$what" = crashes ]; then
    "$harness" crashes "$work/lane-2" "$key.pub" >"$work/crashes.txt" 2>&1 &
    crashes=$!
fi
if [ -n "${commands:-}" ]; then
    status=0
    wait "$commands" || status=$?
    report commands "$status"
fi
if [ -n "${crashes:-}" ]; then
    status=0
    wait "$crashes" || status=$?
    report crashes "$status"
fi
if [ "$what" = all ] || [ "$what" = cycles ]; then
    test "$what" = cycles || "$root/scripts/test_home.sh" "$work/lane-1" "$arch" "$images"
    status=0
    set --
    for home in $homes; do
        set -- "$@" "$home"
    done
    "$harness" cycles "${MAYFLY_CYCLES:-50}" "$key.pub" "$@" >"$work/cycles.txt" 2>&1 || status=$?
    report cycles "$status"
fi
exit "$failed"
