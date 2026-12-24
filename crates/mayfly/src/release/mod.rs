mod error;
mod history;
mod images;
mod manifest;
mod signature;
pub mod swap;
#[cfg(test)]
mod tests;

pub use error::ReleaseError;
pub use history::History;
pub use images::{ImageStore, Rollback, VerifiedImages, VerifiedMachine};
pub use manifest::{FileEntry, MachineFiles, Machines, Manifest, SerialNumber};
pub use signature::{NAMESPACE, TrustedKeys};

pub const MANIFEST_NAME: &str = "manifest.json";
pub const SIGNATURE_NAME: &str = "manifest.json.sig";
