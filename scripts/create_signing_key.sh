#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
folder=${1:-$HOME/mayfly-release-key}
key="$folder/release"
public="$root/keys/release.pub"

stop() {
    printf 'create_signing_key.sh: %s\n' "$*" >&2
    exit 1
}

case "$folder" in
    /*) ;;
    *) stop "give the folder as a full path" ;;
esac
case "$folder/" in
    "$root"/*) stop "keep the private key outside the repository" ;;
esac
test ! -e "$key" || stop "$key exists already. Nothing was changed"
test ! -s "$public" || stop "keys/release.pub holds a key already. Replacing it would lock out every installed copy"

cat <<TEXT
This creates the key that signs every Mayfly release.
Whoever has it and its passphrase can publish images that Mayfly accepts.

Choose a passphrase of at least five random words. You will not see it as you type.

TEXT
mkdir -p "$folder"
chmod 700 "$folder"
ssh-keygen -t ed25519 -a 200 -C mayfly-release -f "$key" >/dev/null || stop "no key was created"
if ssh-keygen -y -P '' -f "$key" >/dev/null 2>&1; then
    rm -f "$key" "$key.pub"
    stop "the passphrase was empty, so the key was deleted. Run this again"
fi
cp "$key.pub" "$public"

cat <<TEXT

Done.

  Private key   $key
  Public key    keys/release.pub (commit this one)

Next:

1. Back up. Copy the private key to a USB drive that you keep somewhere safe.
   Keep the passphrase in your password manager, not on that drive.
   Without the key you cannot publish updates that installed copies accept.

2. Give GitHub the key for releases. Both go into the protected environment
   "release", which waits for your approval each time:

     gh secret set SIGNING_KEY --env release <"$key"
     gh secret set SIGNING_PASSPHRASE --env release

   The second command asks for the passphrase. Do not write it on the command line.

3. Never paste the private key or the passphrase into a chat, an issue or an email.
TEXT
