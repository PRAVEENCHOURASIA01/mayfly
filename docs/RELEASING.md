# Releasing

Only the owner can release, because only the owner has the signing key and may approve its use.

## Once: create the key

```bash
./scripts/create_signing_key.sh
```

It asks for a passphrase, writes the private key to `~/mayfly-release-key`, and writes the public key to `keys/release.pub`. Commit the public key. Copy the private key to a USB drive, and keep the passphrase in a password manager. If the key is lost, installed copies accept no further update.

Then give both to the protected environment `release`. The second command asks for the passphrase:

```bash
gh secret set SIGNING_KEY --env release <~/mayfly-release-key/release
```

```bash
gh secret set SIGNING_PASSPHRASE --env release
```

The environment needs the owner as required reviewer, and must accept only the branches `main` and `release/*`. GitHub gives the two secrets to a job only after the approval.

## Each release

1. Set the version in `Cargo.toml`, and describe it in `CHANGELOG.md` under a heading with the same number.
2. Merge that into `main`, and start the workflow **Release** there.
3. It runs every check and every test again, builds the programs and images without caches, and shows the hashes of all files.
4. It waits up to 30 days for the approval. After it, the job signs both manifests and the list of hashes, compares each signature with `keys/release.pub`, attests where the files were built and what they contain, and publishes them.
5. It rebuilds the website and pushes a branch `formula/v…` with the Homebrew formula. Merge that branch when its checks have passed.
6. The workflow **Public install** then verifies every published file, and installs from the public command on clean Linux, Windows and macOS machines.

## Security updates

The workflow **Daily** compares the last release with the newest Tor Browser and with Debian's package lists. If something is newer, it prepares the branch `release/v…`, starts the workflow **Release** on it, and opens an issue. Nothing is published before the approval. Merge the branch afterwards, because the next update is prepared from `main`.

GitHub turns off scheduled workflows in a repository without activity for 60 days, and sends an email before.
