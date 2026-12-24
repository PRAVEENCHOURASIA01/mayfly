#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
kit=${3:-$root/out/testkit-$arch}
limit=540
cd "$root" || exit 1

session() {
    name=$1
    shift
    "$root/target/debug/examples/vmtests" gateway "$kit" "$images" "$@" >"$root/out/gateway-$name.txt" 2>&1 &
    session=$!
    (sleep "$limit" && kill -9 "$session") 2>/dev/null &
    guard=$!
    wait "$session"
    code=$?
    kill "$guard" 2>/dev/null
    echo "$code" >"$root/out/gateway-$name.status"
}

session direct out/relays.txt &
session obfs4 out/bridges/obfs4.txt obfs4 &
wait

failed=0
for name in direct obfs4; do
    code=$(cat "$root/out/gateway-$name.status")
    test "$code" = 0 || failed=1
    echo "== $name session, exit $code"
    grep -E '^(PASS|FAIL|NOT RUN|INFO|vmtests)' "$root/out/gateway-$name.txt"
done
exit $failed
