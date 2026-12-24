#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
target=aarch64-apple-darwin
version=0.1.0
work="$root/out/formula"
tap=mayfly-test/local
test "$#" -eq 1 || {
    echo "usage: formula_test.sh <program>" >&2
    exit 2
}
test "${CI:-}" = true || {
    echo "formula_test.sh installs into Homebrew, so it runs only on a CI machine" >&2
    exit 2
}

rm -rf "$work"
mkdir -p "$work/served/download/v$version"
program="$work/served/download/v$version/arm64-mayfly-$target"
cp "$1" "$program"
hash=$(shasum -a 256 "$program" | cut -d ' ' -f 1)
printf '{"version": "%s", "programs": {"%s": {"sha256": "%s"}}}\n' "$version" "$target" "$hash" >"$work/manifest.json"
touch "$work/requests.txt"
python3 "$root/scripts/release_server.py" "$work/served" "$work/requests.txt" "$work/port" &
server=$!
trap 'kill "$server"' EXIT
while [ ! -s "$work/port" ]; do sleep 0.05; done

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
python3 "$root/scripts/make_formula.py" "$work/manifest.json" "$work/public.rb"
brew tap-new --no-git "$tap"
folder=$(brew --repository "$tap")/Formula
cp "$work/public.rb" "$folder/mayfly.rb"
brew style "$tap"
python3 "$root/scripts/make_formula.py" "$work/manifest.json" "$folder/mayfly.rb" "http://127.0.0.1:$(cat "$work/port")"
brew install "$tap/mayfly"
brew test "$tap/mayfly"

prefix=$(brew --prefix)
cmp "$program" "$prefix/bin/mayfly" && echo "PASS  Homebrew installs the program of the release"
test -e "$prefix/share/man/man1/mayfly-up.1" && echo "PASS  the manual pages are installed"
test -e "$prefix/share/zsh/site-functions/_mayfly" && echo "PASS  the completions are installed"
codesign -d --entitlements - --xml "$prefix/bin/qemu-system-aarch64" 2>/dev/null | grep -q com.apple.security.hypervisor && echo "PASS  its QEMU may use the hypervisor"
status=0
"$prefix/bin/mayfly" doctor || status=$?
case "$status" in
    0 | 3) echo "PASS  doctor runs: exit $status" ;;
    *) exit 1 ;;
esac
brew uninstall "$tap/mayfly"
test ! -e "$prefix/bin/mayfly" && echo "PASS  Homebrew removes it"
