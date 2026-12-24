#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
builder="$root/scripts/builder.sh"
image=$1
MKOSI_VERSION=$(sed -n s/^MKOSI_VERSION=//p "$root/images/versions")
MKOSI_COMMIT=$(sed -n s/^MKOSI_COMMIT=//p "$root/images/versions")

"$root/images/stage.sh" arm64
"$builder" push
"$builder" run "mkdir -p mayfly/out/stage/arm64"
rsync -a --delete -e "ssh -q -i $root/out/builder/ssh -p 22022 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null" \
    "$root/out/stage/arm64/$image.tar" builder@127.0.0.1:mayfly/out/stage/arm64/
"$builder" run "test -d mkosi || git clone -q --branch $MKOSI_VERSION https://github.com/systemd/mkosi mkosi; test \"\$(git -C mkosi rev-parse HEAD)\" = $MKOSI_COMMIT"
"$builder" run "cd mayfly && sudo env MKOSI=/home/builder/mkosi/bin/mkosi PYTHONDONTWRITEBYTECODE=1 ./images/build.sh $image arm64"
"$builder" run "cd mayfly/out/images/arm64 && sudo chown -R builder: . && ls -la"
mkdir -p "$root/out/images/arm64"
"$builder" pull "mayfly/out/images/arm64/$image.*" "$root/out/images/arm64/"
ls -la "$root/out/images/arm64"
