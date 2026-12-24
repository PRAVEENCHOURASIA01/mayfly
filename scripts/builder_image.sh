#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
builder="$root/scripts/builder.sh"
MKOSI_VERSION=$(sed -n s/^MKOSI_VERSION=//p "$root/images/versions")
MKOSI_COMMIT=$(sed -n s/^MKOSI_COMMIT=//p "$root/images/versions")
logs="$root/out/logs"
test "$#" -gt 0 || {
    echo "usage: builder_image.sh <image>..." >&2
    exit 2
}

mkdir -p "$logs" "$root/out/images/arm64"
"$root/images/stage.sh" arm64
cp "$root/out/stage/arm64/browser.digest" "$root/out/images/arm64/"
"$builder" push
"$builder" push-stage arm64
"$builder" run "test -d mkosi || git clone -q --branch $MKOSI_VERSION https://github.com/systemd/mkosi mkosi; test \"\$(git -C mkosi rev-parse HEAD)\" = $MKOSI_COMMIT"

reach() {
    for _ in 1 2 3; do
        status=0
        "$builder" "$@" || status=$?
        test "$status" = 255 || return "$status"
        echo "the connection to the builder was lost, trying again"
        sleep 2
    done
    return 255
}

build() {
    reach run "cd mayfly && sudo env MAYFLY_QUICK_IMAGE=${MAYFLY_QUICK_IMAGE:-} MKOSI=/home/builder/mkosi/bin/mkosi PYTHONDONTWRITEBYTECODE=1 ./images/build.sh $1 arm64 && sudo chown -R builder: out/images/arm64"
    reach pull "mayfly/out/images/arm64/$1.*" "$root/out/images/arm64/"
}

failed=0
running=""
for image in "$@"; do
    build "$image" >"$logs/build-$image.txt" 2>&1 &
    running="$running $image:$!"
done
for entry in $running; do
    if wait "${entry#*:}"; then
        echo "PASS  ${entry%:*}"
    else
        failed=1
        echo "FAIL  ${entry%:*}"
        tail -n 20 "$logs/build-${entry%:*}.txt"
    fi
done
ls -l "$root/out/images/arm64"
exit "$failed"
