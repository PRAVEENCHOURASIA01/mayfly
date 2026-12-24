#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
vmtests="$root/target/debug/examples/vmtests"
logs="$root/out/marker"
mkdir -p "$logs"

gone() {
    tries=0
    while kill -0 "$1" 2>/dev/null || kill -0 "$2" 2>/dev/null; do
        tries=$((tries + 1))
        test "$tries" -lt 40 || return 1
        sleep 0.05
    done
}

session() {
    "$vmtests" marker "$images" "$1" 2>"$logs/$1.txt" | {
        read -r _ marker harness gateway desktop || exit 1
        test "$1" != hold || kill -9 "$harness"
        test "$1" != normal || while kill -0 "$harness" 2>/dev/null; do sleep 0.1; done
        if gone "$gateway" "$desktop"; then
            echo "PASS  $1: no machine is left" >&2
        else
            echo "FAIL  $1: a machine is still running" >&2
        fi
        echo "$marker"
    }
}

cd "$root" || exit 1
since=$(date +%s)
markers=$(
    for pair in "normal burn" "crash hold"; do
        for how in $pair; do
            session "$how" &
        done
        wait
    done
)
count=$(echo "$markers" | grep -c mfmarker)
if test "$count" -ne 4; then
    echo "FAIL  only $count of 4 sessions wrote a marker"
    cat "$logs"/*.txt
    exit 1
fi
sleep 3
echo "$markers" | python3 "$root/scripts/search_marker.py" "$since"
