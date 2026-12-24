#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
case "${1:-arm64}" in
    arm64) target=aarch64-unknown-linux-musl linker=CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER ;;
    x86-64) target=x86_64-unknown-linux-musl linker=CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER ;;
    *)
        echo "usage: build_guest.sh arm64|x86-64" >&2
        exit 2
        ;;
esac
if command -v rustup >/dev/null 2>&1; then
    PATH="$(dirname -- "$(rustup which --toolchain "${MAYFLY_TOOLCHAIN:-stable}" rustc)"):$PATH"
    export PATH
fi
env "$linker=rust-lld" cargo build --locked --release -p mayfly-guest --target "$target"
