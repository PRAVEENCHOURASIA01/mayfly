#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
bridges=${3:-obfs4 snowflake meek}
limit=${MAYFLY_BRIDGE_LIMIT:-150}
program="$root/target/debug/mayfly"
work="$root/out/bridge-test"
key="$root/out/test-key"

trap 'rm -rf "$work"/home-*' EXIT
mkdir -p "$work"
test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$key"
export MAYFLY_TEST_KEYS="$key.pub" MAYFLY_TEST_HIDDEN=1

session() {
    log="$work/$1.txt"
    MAYFLY_HOME="$work/home-$1"
    export MAYFLY_HOME
    "$root/scripts/test_home.sh" "$MAYFLY_HOME" "$arch" "$images"
    started=$(date +%s)
    "$program" up --lite --bridge "$1" >"$log" 2>&1 &
    until grep -q '^Ready\|^ERROR' "$log" || test $(($(date +%s) - started)) -gt "$limit"; do
        sleep 0.5
    done
    if grep -q '^Ready' "$log"; then
        echo "PASS  $1: ready after $(($(date +%s) - started)) s"
    else
        echo "FAIL  $1: $(grep '^Tor\|^ERROR' "$log" | tail -n 1) after $(($(date +%s) - started)) s"
    fi
    "$program" burn >/dev/null
    wait
}

for bridge in $bridges; do
    session "$bridge" >"$work/$bridge.verdict" 2>&1 &
done
wait
failed=0
for bridge in $bridges; do
    cat "$work/$bridge.verdict"
    grep -q '^PASS' "$work/$bridge.verdict" || failed=1
    rm -f "$work/$bridge.verdict"
done
exit "$failed"
