#!/bin/sh
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root" || exit 1

toolchain=${MAYFLY_TOOLCHAIN:-stable}
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT

if command -v rustup >/dev/null 2>&1; then
    toolchain_bin=$(dirname -- "$(rustup which --toolchain "$toolchain" rustc 2>/dev/null || command -v rustc)")
    PATH="$toolchain_bin:$PATH"
    export PATH
fi

names=""

start() {
    name=$1
    shift
    names="$names $name"
    (
        "$@" >"$logs/$name.log" 2>&1
        echo $? >"$logs/$name.status"
    ) &
}

cross_lint() {
    CARGO_TARGET_DIR="target/check-$1" cargo clippy --locked --workspace --all-targets --target "$1" -- -D warnings
}

lint_diagnostics() {
    CARGO_TARGET_DIR=target/check-diagnostics cargo clippy --locked --workspace --all-targets --features mayfly-os/diagnostics -- -D warnings
}

native_test() {
    CARGO_TARGET_DIR=target/check-test cargo test --locked --workspace
}

lint_shell() {
    git ls-files -co --exclude-standard '*.sh' '*.chroot' | xargs shellcheck
}

build_time_only() {
    shipped=$(cargo tree --locked --workspace --target all -e normal,no-proc-macro --prefix none) || return 1
    if printf '%s\n' "$shipped" | grep '^basic-toml '; then
        echo "the accepted advisory covers build-time use only"
        return 1
    fi
}

site() {
    npm --prefix site audit --audit-level=low &&
        npm --prefix site run build &&
        node site/tools/check.mjs
}

if [ -d site/node_modules ]; then
    start site site
else
    echo "SKIP  site (run: npm --prefix site ci --ignore-scripts)"
fi
start format cargo fmt --all --check
start format-fuzz cargo fmt --manifest-path fuzz/Cargo.toml --check
start advisories-fuzz cargo audit --deny warnings --file fuzz/Cargo.lock
start lint cargo clippy --locked --workspace --all-targets -- -D warnings
start lint-diagnostics lint_diagnostics
start test native_test
start shell lint_shell
start advisories cargo audit --deny warnings
start build-time-only build_time_only
start policy cargo deny --log-level error check
if command -v zizmor >/dev/null 2>&1; then
    start workflows zizmor --offline --no-progress --min-severity medium .github/workflows
elif command -v uvx >/dev/null 2>&1; then
    start workflows uvx --quiet zizmor@1.33.1 --offline --no-progress --min-severity medium .github/workflows
else
    echo "SKIP  workflows (zizmor is not installed)"
fi
start secrets gitleaks dir . --no-banner --redact --config .gitleaks.toml
start history gitleaks git . --no-banner --redact --config .gitleaks.toml
start comments python3 scripts/no_comments.py
installed=$(rustup target list --toolchain "$toolchain" --installed 2>/dev/null)
for target in x86_64-pc-windows-msvc x86_64-unknown-linux-musl; do
    case "$installed" in
        *"$target"*) start "lint-$target" cross_lint "$target" ;;
        *) echo "SKIP  lint-$target (target not installed)" ;;
    esac
done
wait

failed=0
for name in $names; do
    if [ "$(cat "$logs/$name.status" 2>/dev/null)" = 0 ]; then
        echo "PASS  $name"
    else
        failed=1
        echo "FAIL  $name"
        tail -n 60 "$logs/$name.log" | sed 's/^/      /'
    fi
done
exit $failed
