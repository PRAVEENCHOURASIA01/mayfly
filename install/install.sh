#!/bin/sh
set -eu

RELEASES='@RELEASES@'
KEY='@KEY@'
PROTOCOLS='@PROTOCOLS@'
OLDEST_QEMU=8

usage() {
    cat <<'TEXT'
Installs Mayfly for this user. Not independently audited.

Usage: install.sh [--dry-run] [--yes] [--folder <path>] [--no-images]

  --dry-run         Show every step. Download and change nothing
  --yes             Do not ask before each step
  --folder <path>   Where to put the program. Default: ~/.local/bin
  --no-images       Do not download the system images now

It checks the signature of the release before it uses anything from it.
Remove everything again with: mayfly uninstall
TEXT
}

say() {
    printf '%s\n' "$*"
}

fail() {
    printf 'install.sh: %s\n' "$*" >&2
    exit 1
}

ask() {
    if [ "$dry" = 1 ]; then
        say "  Dry run: not done."
        return 1
    fi
    test "$yes" = 0 || return 0
    printf '  %s [y/N] ' "$1" >/dev/tty
    read -r answer </dev/tty || return 1
    case "$answer" in
        y | Y | yes | Yes) return 0 ;;
        *) return 1 ;;
    esac
}

step() {
    if [ "$show" = 1 ]; then
        say "    $*"
    else
        "$@"
    fi
}

as_administrator() {
    if [ -n "$elevate" ]; then
        step "$elevate" "$@"
    else
        step "$@"
    fi
}

detect_system() {
    system=$(uname -s)
    processor=$(uname -m)
    case "$system-$processor" in
        Darwin-arm64) target=aarch64-apple-darwin ;;
        Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-musl ;;
        Linux-x86_64) target=x86_64-unknown-linux-musl ;;
        Darwin-x86_64) fail "Mayfly needs a Mac with Apple silicon" ;;
        *) fail "Mayfly does not run on $system $processor" ;;
    esac
    case "$target" in
        aarch64-*)
            arch=arm64
            qemu="qemu-system-aarch64"
            ;;
        *)
            arch=x86-64
            qemu="qemu-system-x86_64"
            ;;
    esac
    shared=${XDG_DATA_HOME:-$HOME/.local/share}
    case "$system" in
        Darwin) data="$HOME/Library/Application Support/mayfly" ;;
        *) data="$shared/mayfly" ;;
    esac
    data=${MAYFLY_HOME:-$data}
}

detect_tools() {
    for tool in curl ssh-keygen awk sed mktemp; do
        command -v "$tool" >/dev/null 2>&1 || fail "$tool is needed and was not found"
    done
    elevate=""
    if [ "$(id -u)" != 0 ]; then
        for tool in sudo doas; do
            if command -v "$tool" >/dev/null 2>&1; then
                elevate=$tool
                break
            fi
        done
        test -n "$elevate" || elevate=none
    fi
}

hash_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    else
        shasum -a 256 "$1" | cut -d ' ' -f 1
    fi
}

qemu_version() {
    "$qemu" --version 2>/dev/null | awk 'NR == 1 && /^QEMU emulator version / { split($4, part, "."); print part[1] }'
}

qemu_commands() {
    case "$manager-$arch" in
        brew-*) step brew install qemu ;;
        apt-get-arm64)
            as_administrator apt-get update
            as_administrator apt-get install --yes --no-install-recommends qemu-system-arm qemu-system-gui
            ;;
        apt-get-*)
            as_administrator apt-get update
            as_administrator apt-get install --yes --no-install-recommends qemu-system-x86 qemu-system-gui
            ;;
        dnf-arm64) as_administrator dnf install --assumeyes qemu-system-aarch64 ;;
        dnf-*) as_administrator dnf install --assumeyes qemu-system-x86 ;;
        pacman-arm64) as_administrator pacman --sync --needed qemu-system-aarch64 qemu-ui-gtk qemu-hw-display-virtio-gpu-pci ;;
        pacman-*) as_administrator pacman --sync --needed qemu-system-x86 qemu-ui-gtk qemu-hw-display-virtio-gpu-pci ;;
        zypper-arm64) as_administrator zypper install qemu-arm qemu-ui-gtk qemu-hw-display-virtio-gpu-pci ;;
        zypper-*) as_administrator zypper install qemu-x86 qemu-ui-gtk qemu-hw-display-virtio-gpu-pci ;;
    esac
}

install_qemu() {
    found=$(qemu_version)
    if [ "${found:-0}" -ge "$OLDEST_QEMU" ]; then
        say "QEMU: version $found is installed."
        return
    fi
    manager=""
    case "$system" in
        Darwin) candidates="brew" ;;
        *) candidates="apt-get dnf pacman zypper" ;;
    esac
    for candidate in $candidates; do
        if command -v "$candidate" >/dev/null 2>&1; then
            manager=$candidate
            break
        fi
    done
    case "$system-$manager" in
        Darwin-brew) ;;
        Darwin-*) fail "QEMU is needed. Install Homebrew from https://brew.sh, then run this again" ;;
        Linux-) fail "QEMU $OLDEST_QEMU or newer is needed. Install $qemu and its GTK window from your distribution, then run this again" ;;
        *) test "$elevate" != none || fail "QEMU is needed. Installing it takes administrator rights, and neither sudo nor doas was found" ;;
    esac
    say "QEMU: Mayfly needs version $OLDEST_QEMU or newer. This installs it:"
    show=1
    qemu_commands
    if ! ask "Run that now?"; then
        test "$dry" = 1 || fail "QEMU is needed. Install it, then run this again"
        return
    fi
    show=0
    qemu_commands
    found=$(qemu_version)
    test "${found:-0}" -ge "$OLDEST_QEMU" || fail "$qemu ${found:-is still missing}. Mayfly needs version $OLDEST_QEMU or newer"
    say "QEMU: version $found is installed."
}

allow_virtualization() {
    if [ "$system" = Darwin ]; then
        test "$(sysctl -n kern.hv_support 2>/dev/null || echo 0)" = 1 || say "Virtualization: this Mac does not offer it, so sessions cannot start."
        return
    fi
    if [ ! -e /dev/kvm ]; then
        say "Virtualization: /dev/kvm is missing. Turn on Intel VT-x or AMD-V in the firmware settings of this computer, then restart."
        return
    fi
    if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
        say "Virtualization: KVM is available."
        return
    fi
    if [ "$elevate" = none ]; then
        say "Virtualization: ask an administrator to add you to the group that owns /dev/kvm."
        return
    fi
    group=$(stat -c %G /dev/kvm)
    say "Virtualization: this user may not use /dev/kvm yet. This allows it from the next login on:"
    show=1
    as_administrator usermod --append --groups "$group" "$(id -un)"
    if ask "Run that now?"; then
        show=0
        as_administrator usermod --append --groups "$group" "$(id -un)"
        say "Virtualization: log out and back in before you start a session."
    fi
}

fetch() {
    curl --disable --fail --silent --show-error --location --max-redirs 5 --tlsv1.2 \
        --proto "$PROTOCOLS" --proto-redir "$PROTOCOLS" --connect-timeout 60 --retry 3 --retry-delay 1 --retry-all-errors \
        --max-filesize "$3" --user-agent mayfly --output "$2" "$1" || fail "$1 could not be downloaded"
}

program_fact() {
    sed -n '/^  "programs": {$/,/^  }$/p' "$work/manifest.json" |
        sed -n "/^    \"$target\": {\$/,/^    }/p" |
        sed -n "s/^      \"$1\": \"\{0,1\}\([^\",]*\)\"\{0,1\},\{0,1\}\$/\1/p"
}

refuse_older() {
    test -e "$data/history" || return 0
    newest=$(cat "$data/history")
    offered=$(sed -n 's/^  "serial": \([0-9]*\),$/\1/p' "$work/manifest.json")
    for number in "$newest" "$offered"; do
        case "$number" in
            *[!0-9]* | "") fail "$data/history or the release has no valid serial number. Nothing was installed" ;;
        esac
    done
    test "$offered" -ge "$newest" ||
        fail "the release on offer ($offered) is older than one this computer has used ($newest). Nothing was installed"
}

check_release() {
    fetch "$RELEASES/latest/download/$arch-manifest.json" "$work/manifest.json" 65536
    fetch "$RELEASES/latest/download/$arch-manifest.json.sig" "$work/manifest.json.sig" 65536
    printf 'mayfly-release %s\n' "$KEY" >"$work/signers"
    ssh-keygen -Y verify -f "$work/signers" -I mayfly-release -n mayfly-release \
        -s "$work/manifest.json.sig" <"$work/manifest.json" >/dev/null 2>&1 ||
        fail "the release is not signed with Mayfly's key. Nothing was installed"
    refuse_older
    version=$(sed -n 's/^  "version": "\([0-9A-Za-z.-]*\)",$/\1/p' "$work/manifest.json")
    expected=$(program_fact sha256)
    size=$(program_fact size)
    case "$expected" in
        *[!0-9a-f]* | "") fail "this release has no program for $target" ;;
    esac
    case "$size" in
        *[!0-9]* | "") fail "this release has no program for $target" ;;
    esac
    if [ "${#expected}" != 64 ] || [ -z "$version" ]; then
        fail "this release has no program for $target"
    fi
    megabytes=$(sed '/^  "programs": {/,$d' "$work/manifest.json" | awk '$1 == "\"size\":" { total += $2 } END { printf "%d", total / 1000000 }')
    say "Release: $version, signed with Mayfly's key."
}

record() {
    if ! grep -qxF "$1" "$data/receipt" 2>/dev/null; then
        printf '%s\n' "$1" >>"$data/receipt"
    fi
}

place() {
    if [ -e "$2" ] && [ "$(hash_of "$1")" = "$(hash_of "$2")" ]; then
        record "$2"
        return
    fi
    folder=$(dirname "$2")
    mkdir -p "$folder"
    draft="$folder/.mayfly-draft"
    cp "$1" "$draft"
    chmod "$3" "$draft"
    mv -f "$draft" "$2"
    record "$2"
}

install_program() {
    program="$into/mayfly"
    say "Program: $program"
    if [ "$dry" = 1 ]; then
        say "  Dry run: the signed release would be downloaded from $RELEASES, checked, and put there."
        return
    fi
    if [ -e "$program" ] && ! grep -qxF "$program" "$data/receipt" 2>/dev/null; then
        ask "Another program is there. Replace it?" || fail "nothing was installed"
    fi
    mkdir -p "$data"
    chmod 700 "$data"
    if [ -e "$program" ] && [ "$(hash_of "$program")" = "$expected" ]; then
        say "  Version $version is there already."
        record "$program"
    else
        fetch "$RELEASES/download/v$version/$arch-mayfly-$target" "$work/mayfly" "$size"
        test "$(hash_of "$work/mayfly")" = "$expected" || fail "the program does not match the signed release. Nothing was installed"
        place "$work/mayfly" "$program" 755
        say "  Version $version is installed."
    fi
}

install_extras() {
    if [ "$dry" = 1 ]; then
        say "Completions and manual pages: under $shared"
        return
    fi
    "$program" completions bash >"$work/bash"
    "$program" completions zsh >"$work/zsh"
    "$program" completions fish >"$work/fish"
    place "$work/bash" "$shared/bash-completion/completions/mayfly" 644
    place "$work/zsh" "$shared/zsh/site-functions/_mayfly" 644
    place "$work/fish" "$shared/fish/vendor_completions.d/mayfly.fish" 644
    mkdir "$work/manual"
    "$program" manual "$work/manual"
    for page in "$work/manual"/*.1; do
        place "$page" "$shared/man/man1/$(basename "$page")" 644
    done
    say "Completions and manual pages: installed under $shared"
}

install_images() {
    if [ -e "$data/images/manifest.json" ]; then
        say "System images: installed. \`mayfly update\` fetches newer ones through the Tor network."
        return
    fi
    say "System images: ${megabytes:+$megabytes MB. }This first download does not use the Tor network, so your network can see it."
    if ask "Download them now?"; then
        "$program" update --direct
    elif [ "$dry" = 0 ]; then
        say "  Later: mayfly update --direct"
    fi
}

finish() {
    if [ "$dry" = 1 ]; then
        say "Dry run: nothing was changed."
        return
    fi
    case ":$PATH:" in
        *":$into:"*) say "Done. Start with: mayfly doctor" ;;
        *)
            say "Done. $into is not in your PATH. Add this line to your shell's settings:"
            say "    export PATH=\"$into:\$PATH\""
            say "Then start with: mayfly doctor"
            ;;
    esac
    other=$(command -v mayfly 2>/dev/null || true)
    if [ -n "$other" ] && [ "$other" != "$program" ]; then
        say "Your shell finds another copy first: $other"
    fi
}

main() {
    dry=0
    yes=0
    images=1
    show=0
    into="$HOME/.local/bin"
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --dry-run) dry=1 ;;
            --yes) yes=1 ;;
            --no-images) images=0 ;;
            --folder)
                test "$#" -gt 1 || fail "--folder needs a path"
                into=$2
                shift
                ;;
            --help)
                usage
                return
                ;;
            *) fail "$1 is not an option. Try --help" ;;
        esac
        shift
    done
    case "$into" in
        /*) ;;
        *) fail "--folder needs a path that starts with /" ;;
    esac
    if [ "$dry$yes" = 00 ] && ! (: </dev/tty) 2>/dev/null; then
        fail "there is no terminal to ask in. Use --yes, or --dry-run to see each step"
    fi
    detect_system
    detect_tools
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    trap 'exit 1' HUP INT TERM
    if [ "$dry" = 0 ]; then
        check_release
    fi
    install_qemu
    allow_virtualization
    install_program
    install_extras
    if [ "$images" = 1 ]; then
        install_images
    fi
    finish
}

main "$@"
