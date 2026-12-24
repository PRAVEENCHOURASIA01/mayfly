#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
memory=${3:-2048}
limit=230
window=${MAYFLY_TEST_WINDOW:-}
unset MAYFLY_TEST_WINDOW
cd "$root" || exit 1

session() {
    folder="$root/out/desktop-$1"
    mkdir -p "$folder"
    "$root/target/debug/examples/vmtests" desktop "$images" out/relays.txt "$folder" "$memory" >"$folder/log.txt" 2>&1 &
    session=$!
    (sleep "$limit" && kill -9 "$session") 2>/dev/null &
    guard=$!
    wait "$session"
    echo $? >"$folder/status"
    kill "$guard" 2>/dev/null
}

session first &
(
    test -z "$window" || export MAYFLY_TEST_WINDOW="$window"
    session second
) &
wait

failed=0
for name in first second; do
    code=$(cat "out/desktop-$name/status")
    test "$code" = 0 || failed=1
    echo "== $name session, exit $code"
    grep -E '^(PASS|FAIL|NOT RUN|INFO|KIT|vmtests)' "out/desktop-$name/log.txt"
    grep '^KIT identity' "out/desktop-$name/log.txt" >"out/desktop-$name/identity.txt"
done
if test -s out/desktop-first/identity.txt && cmp -s out/desktop-first/identity.txt out/desktop-second/identity.txt; then
    echo "PASS  test 6, both sessions look the same: $(wc -l <out/desktop-first/identity.txt | tr -d ' ') facts"
else
    echo "FAIL  test 6, the sessions differ or reported nothing"
    diff out/desktop-first/identity.txt out/desktop-second/identity.txt
    failed=1
fi
exit $failed
