#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
logs="$root/out/vm-tests"
key="$root/out/test-key"
cd "$root" || exit 1

mkdir -p "$logs"
rm -f "$logs"/*.txt "$logs"/*.status
test -f "$key" || ssh-keygen -q -t ed25519 -N '' -C throwaway-test-key -f "$key"
failed=0

record() {
    began=$(date +%s)
    log=$1
    shift
    "$@" >"$logs/$log.txt" 2>&1
    code=$?
    test -z "${private:-}" || rmdir "$private" || code=1
    echo "$code $(($(date +%s) - began))" >"$logs/$log.status"
}

start() {
    name=$1
    shift
    parent=${TMPDIR:-/tmp}
    private=$(mktemp -d "${parent%/}/XXX") || exit 1
    group="$group $name"
    record "$name" env "TMPDIR=$private" "XDG_RUNTIME_DIR=$private" "$@" &
}

start_with_real_folders() {
    name=$1
    shift
    private=""
    group="$group $name"
    record "$name" "$@" &
}

finish() {
    wait
    for name in $group; do
        read -r code seconds <"$logs/$name.status"
        passed=$(grep -c '^PASS' "$logs/$name.txt")
        if [ "$code" = 0 ] && ! grep -q '^FAIL\|^vmtests:' "$logs/$name.txt"; then
            echo "PASS  $name: $passed checks in $seconds s"
        else
            failed=1
            echo "FAIL  $name: exit $code after $seconds s"
            grep -v '^PASS' "$logs/$name.txt" | tail -n 40 | sed 's/^/      /'
        fi
    done
}

group=""
start desktop ./scripts/desktop_test.sh "$arch" "$images"
start commands ./scripts/session_test.sh "$arch" "$images" programs
start updates ./scripts/update_test.sh "$arch" "$images"
start signatures ./scripts/signature_test.sh "$arch" "$images"
finish

group=""
start cycles env MAYFLY_LANES=3 ./scripts/session_test.sh "$arch" "$images" cycles
start_with_real_folders marker env MAYFLY_LANES=2 ./scripts/marker_test.sh "$arch" "$images"
finish

group=""
start dashboard python3 -I ./scripts/console_test.py "$arch" "$images"
finish
exit "$failed"
