//! Thin OS capability traits and portable desktop implementations so
//! `podlist-core` stays portable across macOS, Windows, Linux, and future
//! mobile bridges (pod-ejn.4, pod-ejn.5).

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

/// Error returned by an OS credential store implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretError(pub String);

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SecretError {}

/// Secure per-server credential storage (Keychain, Credential Manager, Secret Service).
pub trait SecretsStore: Send + Sync {
    fn read(&self, account: &str) -> Result<Option<String>, SecretError>;
    fn write(&self, account: &str, secret: &str) -> Result<(), SecretError>;
    fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// Cross-platform OS keyring implementation backed by `keyring`
/// (macOS Keychain, Windows Credential Manager, Linux Secret Service).
#[cfg(feature = "keyring")]
#[derive(Debug, Clone)]
pub struct OsKeyringStore {
    service: String,
}

#[cfg(feature = "keyring")]
impl OsKeyringStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }
}

#[cfg(feature = "keyring")]
impl Default for OsKeyringStore {
    fn default() -> Self {
        Self::new("app.podlist.gpui.server")
    }
}

#[cfg(feature = "keyring")]
impl SecretsStore for OsKeyringStore {
    fn read(&self, account: &str) -> Result<Option<String>, SecretError> {
        let entry =
            keyring::Entry::new(&self.service, account).map_err(|e| SecretError(e.to_string()))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(SecretError(err.to_string())),
        }
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        let entry =
            keyring::Entry::new(&self.service, account).map_err(|e| SecretError(e.to_string()))?;
        entry
            .set_password(secret)
            .map_err(|e| SecretError(e.to_string()))
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        let entry =
            keyring::Entry::new(&self.service, account).map_err(|e| SecretError(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(SecretError(err.to_string())),
        }
    }
}

/// In-memory credential store for isolated tests and ephemeral runs.
#[derive(Debug, Default)]
pub struct MemorySecretsStore {
    values: Mutex<HashMap<String, String>>,
}

impl SecretsStore for MemorySecretsStore {
    fn read(&self, account: &str) -> Result<Option<String>, SecretError> {
        Ok(self
            .values
            .lock()
            .map_err(|e| SecretError(e.to_string()))?
            .get(account)
            .cloned())
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.values
            .lock()
            .map_err(|e| SecretError(e.to_string()))?
            .insert(account.to_string(), secret.to_string());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.values
            .lock()
            .map_err(|e| SecretError(e.to_string()))?
            .remove(account);
        Ok(())
    }
}

/// Metadata published to OS Now Playing / media-key surfaces (MPNowPlayingInfoCenter,
/// Windows SMTC, Linux MPRIS).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NowPlayingMetadata {
    pub title: String,
    pub podcast: String,
    pub artwork_url: Option<String>,
    pub duration_seconds: Option<f64>,
    pub position_seconds: f64,
    pub playing: bool,
    pub rate: f64,
}

/// OS media-key and Now Playing adapter.
pub trait MediaControls: Send + Sync {
    fn update(&self, metadata: &NowPlayingMetadata);
    fn clear(&self);
}

/// No-op media controls for headless/test runs.
#[derive(Debug, Default)]
pub struct NoopMediaControls;

impl MediaControls for NoopMediaControls {
    fn update(&self, _metadata: &NowPlayingMetadata) {}
    fn clear(&self) {}
}
