#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
seconds=${1:-55}
toolchain=${MAYFLY_FUZZ_TOOLCHAIN:-nightly-2026-08-15}
logs="$root/out/fuzz"
targets="from_guest to_guest bridge_lines"

cd "$root"
mkdir -p "$logs"
if command -v rustup >/dev/null 2>&1; then
    PATH="$(dirname -- "$(rustup which --toolchain "$toolchain" rustc)"):$PATH"
    export PATH
fi
platform=$(rustc -vV | sed -n 's/^host: //p')
cargo fuzz build --target "$platform"

running=""
for target in $targets; do
    cargo fuzz run --target "$platform" "$target" -- "-max_total_time=$seconds" -max_len=70000 -rss_limit_mb=1024 -timeout=5 -print_final_stats=1 >"$logs/$target.txt" 2>&1 &
    running="$running $target:$!"
done
failed=0
for entry in $running; do
    target=${entry%:*}
    if wait "${entry#*:}"; then
        verdict=PASS
    else
        verdict=FAIL
        failed=1
    fi
    runs=$(sed -n 's/^stat::number_of_executed_units: *//p' "$logs/$target.txt")
    features=$(sed -n 's/.* cov: \([0-9]*\) ft: \([0-9]*\).*/\1 edges, \2 features/p' "$logs/$target.txt" | tail -n 1)
    echo "$verdict  $target: ${runs:-0} inputs in $seconds s, ${features:-no coverage}"
    test "$verdict" = PASS || tail -n 30 "$logs/$target.txt"
done
exit "$failed"
