use ssh_key::{PublicKey, SshSig};

use super::ReleaseError;

pub const NAMESPACE: &str = "mayfly-release";
const EMBEDDED: &str = include_str!("../../../../keys/release.pub");

#[derive(Clone, Debug)]
pub struct TrustedKeys(Vec<PublicKey>);

impl TrustedKeys {
    pub fn embedded() -> Result<Self, ReleaseError> {
        Self::parse(EMBEDDED)
    }

    pub fn parse(text: &str) -> Result<Self, ReleaseError> {
        let keys = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PublicKey::from_openssh)
            .collect::<Result<Vec<_>, _>>()
            .map_err(ReleaseError::TrustedKey)?;
        if keys.is_empty() {
            return Err(ReleaseError::NoTrustedKey);
        }
        Ok(TrustedKeys(keys))
    }

    pub fn check(&self, message: &[u8], signature: &[u8]) -> Result<(), ReleaseError> {
        let signature =
            SshSig::from_pem(signature).map_err(|_| ReleaseError::MalformedSignature)?;
        self.0
            .iter()
            .any(|key| key.verify(NAMESPACE, message, &signature).is_ok())
            .then_some(())
            .ok_or(ReleaseError::Untrusted)
    }
}
