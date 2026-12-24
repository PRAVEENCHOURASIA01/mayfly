use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};
use ssh_key::private::{Ed25519Keypair, KeypairData};
use ssh_key::{HashAlg, LineEnding, PrivateKey};

use super::*;

const LINE: &str =
    "roothash=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa quiet";
const FILES: [&str; 6] = [
    "gateway.vmlinuz",
    "gateway.initrd",
    "gateway.raw",
    "desktop.vmlinuz",
    "desktop.initrd",
    "desktop.raw",
];

struct Fixture {
    folder: PathBuf,
    key: PrivateKey,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

impl Fixture {
    fn new() -> Self {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).unwrap();
        let name: String = seed[..8].iter().map(|byte| format!("{byte:02x}")).collect();
        let folder = std::env::temp_dir().join(format!("mayfly-test-{name}"));
        fs::create_dir(&folder).unwrap();
        for file in FILES {
            fs::write(folder.join(file), format!("contents of {file}")).unwrap();
        }
        let key = PrivateKey::new(
            KeypairData::Ed25519(Ed25519Keypair::from_seed(&seed)),
            "test",
        )
        .unwrap();
        let fixture = Fixture { folder, key };
        fixture.release(5);
        fixture
    }

    fn manifest(&self, serial: u64) -> serde_json::Value {
        let entry = |name: &str| {
            let bytes = fs::read(self.folder.join(name)).unwrap();
            let hash: String = Sha256::digest(&bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            serde_json::json!({ "name": name, "size": bytes.len(), "sha256": hash })
        };
        let machine = |name: &str| {
            serde_json::json!({
                "kernel": entry(&format!("{name}.vmlinuz")),
                "initrd": entry(&format!("{name}.initrd")),
                "image": entry(&format!("{name}.raw")),
                "command_line": LINE,
            })
        };
        serde_json::json!({
            "format": 1,
            "serial": serial,
            "version": "0.1.0",
            "architecture": "arm64",
            "tor_browser": "16.0.4",
            "machines": { "gateway": machine("gateway"), "desktop": machine("desktop") },
            "programs": {},
        })
    }

    fn release(&self, serial: u64) {
        self.sign(&self.manifest(serial), NAMESPACE);
    }

    fn sign(&self, manifest: &serde_json::Value, namespace: &str) {
        let bytes = serde_json::to_vec(manifest).unwrap();
        let signature = self.key.sign(namespace, HashAlg::Sha512, &bytes).unwrap();
        fs::write(self.folder.join(MANIFEST_NAME), &bytes).unwrap();
        fs::write(
            self.folder.join(SIGNATURE_NAME),
            signature.to_pem(LineEnding::LF).unwrap(),
        )
        .unwrap();
    }

    fn verify_with(&self, rollback: Rollback) -> Result<VerifiedImages, ReleaseError> {
        let keys = TrustedKeys::parse(&self.key.public_key().to_openssh().unwrap()).unwrap();
        let history = History::at(self.folder.join("state").join("newest"));
        ImageStore::new(self.folder.clone(), "arm64").verify(&keys, &history, rollback)
    }

    fn verify(&self) -> Result<VerifiedImages, ReleaseError> {
        self.verify_with(Rollback::Refuse)
    }

    fn flip(&self, name: &str, position: usize) {
        let path = self.folder.join(name);
        let mut bytes = fs::read(&path).unwrap();
        let position = position % bytes.len();
        bytes[position] ^= 1;
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn a_signed_release_is_accepted() {
    let fixture = Fixture::new();
    let images = fixture.verify().unwrap();
    assert_eq!(images.manifest().serial, SerialNumber(5));
    assert_eq!(images.gateway().command_line, LINE);
    assert!(images.desktop().image.ends_with("desktop.raw"));
}

#[test]
fn one_changed_byte_in_any_image_file_is_refused() {
    for file in FILES {
        let fixture = Fixture::new();
        fixture.flip(file, 3);
        assert!(
            matches!(fixture.verify(), Err(ReleaseError::Damaged { name }) if name == file),
            "{file}"
        );
    }
}

#[test]
fn every_changed_byte_in_the_manifest_is_refused() {
    let fixture = Fixture::new();
    let length = fs::read(fixture.folder.join(MANIFEST_NAME)).unwrap().len();
    for position in 0..length {
        fixture.flip(MANIFEST_NAME, position);
        assert!(
            matches!(fixture.verify(), Err(ReleaseError::Untrusted)),
            "{position}"
        );
        fixture.flip(MANIFEST_NAME, position);
    }
    fixture.verify().unwrap();
}

#[test]
fn a_changed_signature_never_becomes_valid_for_another_manifest() {
    let fixture = Fixture::new();
    let signature = fs::read(fixture.folder.join(SIGNATURE_NAME)).unwrap();
    let mut other = fixture.manifest(6);
    other["version"] = "9.9.9".into();
    fs::write(
        fixture.folder.join(MANIFEST_NAME),
        serde_json::to_vec(&other).unwrap(),
    )
    .unwrap();
    fs::write(fixture.folder.join(SIGNATURE_NAME), signature).unwrap();
    assert!(matches!(fixture.verify(), Err(ReleaseError::Untrusted)));
}

#[test]
fn another_key_or_another_purpose_is_refused() {
    let fixture = Fixture::new();
    let stranger = Fixture::new();
    for name in [MANIFEST_NAME, SIGNATURE_NAME] {
        fs::copy(stranger.folder.join(name), fixture.folder.join(name)).unwrap();
    }
    assert!(matches!(fixture.verify(), Err(ReleaseError::Untrusted)));
    fixture.sign(&fixture.manifest(5), "file");
    assert!(matches!(fixture.verify(), Err(ReleaseError::Untrusted)));
}

#[test]
fn an_older_release_needs_an_explicit_override() {
    let fixture = Fixture::new();
    fixture.verify().unwrap();
    fixture.release(4);
    assert!(matches!(
        fixture.verify(),
        Err(ReleaseError::Older {
            offered: SerialNumber(4),
            newest: SerialNumber(5)
        })
    ));
    fixture.verify_with(Rollback::AllowOnce).unwrap();
    assert!(matches!(fixture.verify(), Err(ReleaseError::Older { .. })));
    fixture.release(6);
    fixture.verify().unwrap();
}

#[test]
fn a_refused_release_does_not_change_the_history() {
    let fixture = Fixture::new();
    fixture.verify().unwrap();
    fixture.release(9);
    fixture.flip("desktop.raw", 0);
    assert!(matches!(
        fixture.verify(),
        Err(ReleaseError::Damaged { .. })
    ));
    fixture.flip("desktop.raw", 0);
    fixture.release(6);
    fixture.verify().unwrap();
}

#[test]
fn damaged_history_is_an_error_and_not_a_fresh_start() {
    let fixture = Fixture::new();
    fixture.verify().unwrap();
    fs::write(fixture.folder.join("state").join("newest"), "none").unwrap();
    assert!(matches!(fixture.verify(), Err(ReleaseError::Read { .. })));
}

#[test]
fn signed_nonsense_is_still_refused() {
    let fixture = Fixture::new();
    let good = fixture.manifest(7);
    let changes: [(&str, serde_json::Value); 7] = [
        ("/machines/gateway/kernel/name", "../kernel".into()),
        ("/machines/gateway/kernel/name", ".hidden".into()),
        ("/machines/gateway/kernel/name", "desktop.raw".into()),
        ("/machines/desktop/image/sha256", "00".into()),
        ("/machines/desktop/command_line", "quiet".into()),
        (
            "/machines/desktop/command_line",
            format!("{LINE} {LINE}").into(),
        ),
        ("/format", 2.into()),
    ];
    for (pointer, value) in changes {
        let mut manifest = good.clone();
        *manifest.pointer_mut(pointer).unwrap() = value;
        fixture.sign(&manifest, NAMESPACE);
        assert!(
            matches!(fixture.verify(), Err(ReleaseError::MalformedManifest(_))),
            "{pointer}"
        );
    }
}

#[test]
fn images_for_another_processor_are_refused() {
    let fixture = Fixture::new();
    let mut manifest = fixture.manifest(5);
    manifest["architecture"] = "x86-64".into();
    fixture.sign(&manifest, NAMESPACE);
    assert!(matches!(
        fixture.verify(),
        Err(ReleaseError::WrongArchitecture { .. })
    ));
}

#[test]
fn a_build_without_a_key_trusts_nothing() {
    assert!(matches!(
        TrustedKeys::parse("\n"),
        Err(ReleaseError::NoTrustedKey)
    ));
}
