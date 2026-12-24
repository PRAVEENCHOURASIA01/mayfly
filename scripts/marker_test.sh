#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
vmtests="$root/target/debug/examples/vmtests"
logs="$root/out/marker"
key="$root/out/test-key"
ways="normal burn crash killed"

cd "$root" || exit 1
mkdir -p "$logs"
clean() {
    for record in "$logs"/home-*/session.json; do
        test -f "$record" || continue
        folder=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["folder"])' "$record")
        case "$folder" in
            */mayfly-[0-9a-f]*) rm -rf "$folder" ;;
        esac
    done
    rm -rf "$logs"/home-*
}

trap clean EXIT
test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$key"

session() {
    "$root/scripts/test_home.sh" "$logs/home-$1" "$arch" "$images"
    if "$vmtests" marker "$logs/home-$1" "$key.pub" "$1" >"$logs/$1.marker" 2>"$logs/$1.txt"; then
        echo "PASS  $1: no machine is left ($(tail -n 1 "$logs/$1.txt"))"
    else
        echo "FAIL  $1: $(cat "$logs/$1.txt")"
    fi
}

since=$(date +%s)
started=0
for how in $ways; do
    session "$how" &
    started=$((started + 1))
    test $((started % ${MAYFLY_LANES:-4})) -ne 0 || wait
done
wait
set --
for how in $ways; do
    set -- "$@" "$logs/home-$how"
done
markers=$(cat "$logs"/*.marker | sed -n 's/^MARKER //p')
rm -f "$logs"/*.marker
count=$(echo "$markers" | grep -c mfmarker)
if test "$count" -ne 4; then
    echo "FAIL  only $count of 4 sessions wrote a marker"
    exit 1
fi
sleep 3
echo "$markers" | python3 "$root/scripts/search_marker.py" "$since" "$@"
