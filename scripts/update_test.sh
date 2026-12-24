#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
arch=${1:-arm64}
images=${2:-$root/out/images/$arch}
work="$root/out/updates"
key="$root/out/test-key"
target=$(rustc -vV | sed -n 's/^host: //p' | sed 's/-gnu$/-musl/')
export MAYFLY_TEST_KEYS="$key.pub"

case "$(uname -s)" in
    Darwin) clone="cp -c" ;;
    *) clone="cp --reflink=auto" ;;
esac

rm -rf "$work"
mkdir -p "$work"
server=""
trap 'test -z "$server" || { kill "$server"; wait "$server" 2>/dev/null || true; }; rm -rf "$work"/release "$work"/home "$work"/bin "$work"/session-*' EXIT

failed=0
check() {
    if [ "$2" = "$3" ]; then
        echo "PASS  $1"
    else
        echo "FAIL  $1: expected $2, got $3"
        failed=1
    fi
}

make_release() {
    serial=$1
    version=$2
    program=$3
    "$root/scripts/test_home.sh" "$work/session-$serial" "$arch" "$images"
    folder="$work/session-$serial/images"
    for name in gateway desktop; do
        cp "$images/$name.cmdline" "$folder/"
    done
    if [ "$serial" != 1 ]; then
        printf 'release %s' "$serial" >>"$folder/gateway.initrd"
    fi
    cp "$program" "$folder/mayfly-$target"
    python3 "$root/scripts/make_manifest.py" "$folder" "$arch" "$serial" "$version"
    rm "$folder/gateway.cmdline" "$folder/desktop.cmdline"
    "$root/scripts/sign_manifest.sh" "$folder/manifest.json" "$key" >/dev/null 2>&1
}

publish() {
    folder="$work/session-$1/images"
    rm -rf "$work/release"
    mkdir -p "$work/release/latest/download" "$work/release/download/v$2"
    for file in "$folder"/*; do
        name="$arch-$(basename "$file")"
        case "$name" in
            *manifest*) cp "$file" "$work/release/latest/download/$name" ;;
            *) $clone "$file" "$work/release/download/v$2/$name" ;;
        esac
    done
}

mayfly() {
    status=0
    MAYFLY_HOME="$work/home" "$work/bin/mayfly" "$@" >"$work/output.txt" 2>&1 || status=$?
}

installed() {
    python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["serial"])' "$work/home/images/manifest.json"
}

mkdir -p "$work/bin" "$work/home"
cp "$root/target/debug/mayfly" "$work/bin/mayfly"
printf '#!/bin/sh\necho replaced\n' >"$work/new-program"
make_release 1 0.1.0-one "$work/bin/mayfly" &
first=$!
make_release 2 0.1.0-two "$work/new-program" &
second=$!
wait "$first"
wait "$second"
publish 1 0.1.0-one
touch "$work/requests.txt"
python3 "$root/scripts/release_server.py" "$work/release" "$work/requests.txt" "$work/port" &
server=$!
while [ ! -s "$work/port" ]; do sleep 0.05; done
MAYFLY_TEST_RELEASES="http://127.0.0.1:$(cat "$work/port")"
export MAYFLY_TEST_RELEASES

mayfly update
check "without images, an update asks for --direct" 3 "$status"
grep -q -- "--direct" "$work/output.txt" || check "the message names --direct" yes no

mayfly update --direct
check "the first download succeeds" 0 "$status"
check "release 1 is installed" 1 "$(installed)"
check "a cut connection was resumed" yes "$(grep -q '^cut ' "$work/requests.txt" && grep -q '^206 ' "$work/requests.txt" && echo yes || echo no)"
mayfly verify
check "the downloaded images verify" 0 "$status"

: >"$work/requests.txt"
mayfly update --direct
check "a second update has nothing to do" 0 "$status"
check "it downloads only the signed manifest" 2 "$(grep -c '^20' "$work/requests.txt")"
mayfly update --direct --check --json
check "--check reports current images" True "$(python3 -c 'import json, sys; text = open(sys.argv[1]).read(); print(json.loads(text[text.index("{"):])["images_current"])' "$work/output.txt")"

publish 2 0.1.0-two
printf 'x' | dd of="$work/release/download/v0.1.0-two/$arch-gateway.initrd" bs=1 seek=1000 conv=notrunc 2>/dev/null
mayfly update --direct
check "one changed byte in a download is refused" 6 "$status"
check "the old images stay after a refusal" 1 "$(installed)"

publish 2 0.1.0-two
printf 'extra' >>"$work/release/download/v0.1.0-two/$arch-gateway.initrd"
mayfly update --direct
check "a file longer than the manifest says is refused" 1 "$status"
check "the old images stay after a longer file" 1 "$(installed)"

publish 2 0.1.0-two
printf ' ' >>"$work/release/latest/download/$arch-manifest.json"
mayfly update --direct
check "a changed manifest is refused" 6 "$status"

publish 2 0.1.0-two
rm "$work/release/download/v0.1.0-two/$arch-gateway.initrd"
mayfly update --direct
check "a missing file is reported" 1 "$status"
check "the old images stay after a missing file" 1 "$(installed)"

publish 2 0.1.0-two
: >"$work/requests.txt"
printf '%s\n' "$work/bin/mayfly" >"$work/home/receipt"
mayfly update --direct
check "the newer release installs" 0 "$status"
check "release 2 is installed" 2 "$(installed)"
check "unchanged files are not downloaded again" 0 "$(grep -c 'raw\|vmlinuz' "$work/requests.txt")"
check "a program from the installer is replaced" replaced "$("$work/bin/mayfly")"
left=$(find "$work/home" -mindepth 1 -maxdepth 1 -exec basename {} \; | sort | tr '\n' ' ')
check "no partial files are left" "history images receipt session.lock " "$left"

cp "$root/target/debug/mayfly" "$work/bin/mayfly"
publish 1 0.1.0-one
mayfly update --direct
check "an older release is refused" 6 "$status"
check "release 2 stays after an older offer" 2 "$(installed)"

exit "$failed"
