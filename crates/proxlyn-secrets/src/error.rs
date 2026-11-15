//! Error types for Windows Credential Manager and DPAPI secret operations.

use thiserror::Error;

/// Errors that can occur during secret storage, retrieval, or cryptographic operations.
#[derive(Debug, Error)]
pub enum SecretError {
    /// Windows Credential Manager error with Win32 system error code.
    #[error("Windows Credential Manager error (code: {0})")]
    CredManError(u32),

    /// DPAPI encryption or decryption error with Win32 system error code.
    #[error("DPAPI encryption/decryption error (code: {0})")]
    DpapiError(u32),

    /// Invalid secret format or UTF-8 decoding error.
    #[error("Invalid secret format or UTF-8 decoding error: {0}")]
    InvalidSecret(String),

    /// Standard I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
