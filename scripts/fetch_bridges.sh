#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
"$root/images/stage.sh" lists >/dev/null
mkdir -p "$root/out/bridges"
for name in obfs4 snowflake meek; do
    jq -r --arg name "$name" '.bridges[$name][]' "$root/out/stage/lists/pt_config.json" |
        grep -oE '([0-9]{1,3}\.){3}[0-9]{1,3}:' | tr -d : | sort -u >"$root/out/bridges/$name.txt"
    test -s "$root/out/bridges/$name.txt"
done
