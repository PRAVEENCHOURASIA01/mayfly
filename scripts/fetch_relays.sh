#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$root/out"

source_tree=https://gitlab.torproject.org/tpo/core/tor/-/raw/main/src/app/config
curl -fsSL --max-time 60 -o "$work/onionoo" 'https://onionoo.torproject.org/details?type=relay&last_seen_days=0-7&fields=or_addresses' &
relays=$!
curl -fsSL --max-time 60 -o "$work/authorities" "$source_tree/auth_dirs.inc" &
authorities=$!
curl -fsSL --max-time 60 -o "$work/fallbacks" "$source_tree/fallback_dirs.inc" &
fallbacks=$!
wait "$relays"
wait "$authorities"
wait "$fallbacks"

jq -r '.relays[].or_addresses[]' "$work/onionoo" >"$work/all"
cat "$work/authorities" "$work/fallbacks" >>"$work/all"
grep -oE '([0-9]{1,3}\.){3}[0-9]{1,3}' "$work/all" | sort -u >"$root/out/relays.txt"
count=$(wc -l <"$root/out/relays.txt" | tr -d ' ')
test "$count" -gt 3000
echo "$count relay, authority and fallback addresses"
