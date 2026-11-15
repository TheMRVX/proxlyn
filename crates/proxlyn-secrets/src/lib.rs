//! Windows Credential Manager and DPAPI persistent secret storage for Proxlyn.
//!
//! Provides secure credential storage primitives:
//! - [`CredentialManagerStore`]: Interactive profile storage using the Windows Credential Manager (`wincred.h`).
//! - [`DpapiStore`]: Headless service and daemon storage using Windows Data Protection API (`CryptProtectData`/`CryptUnprotectData`).
//! - In-place memory zeroization of raw Win32 buffers before freeing via `CredFree` or `LocalFree`.
//! - Secrets returned strictly wrapped in [`proxlyn_core::ProxySecret`].

#![deny(missing_docs)]

pub mod credman;
pub mod dpapi;
pub mod error;

pub use credman::CredentialManagerStore;
pub use dpapi::DpapiStore;
pub use error::SecretError;
pub use proxlyn_core::ProxySecret;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_instantiation() {
        let credman = CredentialManagerStore::new();
        assert_eq!(credman.target_prefix(), "Proxlyn/proxy");
        assert_eq!(credman.target_name("abc"), "Proxlyn/proxy/abc");

        let dpapi = DpapiStore::new();
        let _ = dpapi;
    }

    #[test]
    fn test_credman_custom_prefix() {
        let credman = CredentialManagerStore::with_target_prefix("TestPrefix");
        assert_eq!(credman.target_prefix(), "TestPrefix");
        assert_eq!(credman.target_name("123"), "TestPrefix/123");
    }

    #[test]
    fn test_error_display() {
        let err = SecretError::CredManError(1168);
        assert!(err.to_string().contains("1168"));

        let err = SecretError::DpapiError(5);
        assert!(err.to_string().contains("5"));

        let err = SecretError::InvalidSecret("test error".to_string());
        assert!(err.to_string().contains("test error"));
    }
}
