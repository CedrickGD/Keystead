//! Keystead core library: crypto, vault file format, storage, data model,
//! generator, TOTP, URL matching, health report, leaked-password check (HIBP
//! k-anonymity hashing, no networking), import/export, settings, clipboard
//! policy (pluggable platform backend) and vault-file headers for sync. No
//! UI and no IPC. See docs/ARCHITECTURE.md for the contract.

pub mod attachments;
pub mod clipboard;
pub mod crypto;
pub mod discord;
pub mod error;
pub mod export;
pub mod format;
pub mod generator;
pub mod health;
pub mod icons;
pub mod import;
pub mod matching;
pub mod model;
pub mod paths;
pub mod pwned;
pub mod settings;
pub mod store;
pub mod sync;
pub mod totp;
mod util;
pub mod vault;

pub use crypto::KdfParams;
pub use error::{Error, Result};
pub use store::VaultStore;
pub use vault::UnlockedVault;
