//! DPAPI persistent secret storage implementation for Windows headless services and daemons.

use std::slice;

use proxlyn_core::ProxySecret;
use windows_sys::Win32::Foundation::{GetLastError, LocalFree, HLOCAL};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN,
    CRYPT_INTEGER_BLOB,
};
use zeroize::Zeroize;

use crate::error::SecretError;

/// RAII cleanup guard for Win32 memory allocated via `LocalAlloc` (returned by DPAPI).
struct LocalBufferGuard {
    blob: CRYPT_INTEGER_BLOB,
    zero_on_drop: bool,
}

impl LocalBufferGuard {
    fn new(blob: CRYPT_INTEGER_BLOB, zero_on_drop: bool) -> Self {
        Self { blob, zero_on_drop }
    }
}

impl Drop for LocalBufferGuard {
    fn drop(&mut self) {
        if !self.blob.pbData.is_null() && self.blob.cbData > 0 {
            if self.zero_on_drop {
                // SAFETY: pbData is valid for cbData bytes as allocated by DPAPI.
                let slice = unsafe {
                    slice::from_raw_parts_mut(self.blob.pbData, self.blob.cbData as usize)
                };
                slice.zeroize();
            }
            // SAFETY: pbData was allocated by CryptProtectData or CryptUnprotectData via LocalAlloc.
            unsafe {
                LocalFree(self.blob.pbData as HLOCAL);
            }
        }
    }
}

/// DPAPI secret store protecting secrets via the Windows Data Protection API (`CryptProtectData`/`CryptUnprotectData`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DpapiStore;

impl DpapiStore {
    /// Creates a new `DpapiStore`.
    pub fn new() -> Self {
        Self
    }

    /// Protects (encrypts) the provided plaintext bytes using machine-scoped DPAPI.
    ///
    /// Cryptographic flags: `CRYPTPROTECT_LOCAL_MACHINE | CRYPTPROTECT_UI_FORBIDDEN`.
    pub fn protect(&self, data: &[u8]) -> Result<Vec<u8>, SecretError> {
        self.protect_with_entropy(data, None)
    }

    /// Protects (encrypts) the provided plaintext bytes using machine-scoped DPAPI and optional entropy.
    pub fn protect_with_entropy(
        &self,
        data: &[u8],
        entropy: Option<&[u8]>,
    ) -> Result<Vec<u8>, SecretError> {
        let data_in = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };

        let entropy_blob = entropy.map(|e| CRYPT_INTEGER_BLOB {
            cbData: e.len() as u32,
            pbData: e.as_ptr() as *mut u8,
        });
        let p_entropy = match &entropy_blob {
            Some(b) => b as *const CRYPT_INTEGER_BLOB,
            None => core::ptr::null(),
        };

        let mut data_out = CRYPT_INTEGER_BLOB::default();
        let flags = CRYPTPROTECT_LOCAL_MACHINE | CRYPTPROTECT_UI_FORBIDDEN;

        // SAFETY: data_in references valid input memory. data_out will be populated by CryptProtectData.
        let success = unsafe {
            CryptProtectData(
                &data_in,
                core::ptr::null(),
                p_entropy,
                core::ptr::null(),
                core::ptr::null(),
                flags,
                &mut data_out,
            )
        };

        if success == 0 {
            let err = unsafe { GetLastError() };
            return Err(SecretError::DpapiError(err));
        }

        // Output ciphertext is not plaintext secret, so zero_on_drop = false.
        let _guard = LocalBufferGuard::new(data_out, false);
        let ciphertext = if data_out.pbData.is_null() || data_out.cbData == 0 {
            Vec::new()
        } else {
            // SAFETY: `pbData` is non-null and valid for `cbData` bytes as allocated by `CryptProtectData`.
            unsafe { slice::from_raw_parts(data_out.pbData, data_out.cbData as usize) }.to_vec()
        };

        Ok(ciphertext)
    }

    /// Unprotects (decrypts) the provided ciphertext bytes using DPAPI.
    ///
    /// Cryptographic flags: `CRYPTPROTECT_UI_FORBIDDEN`.
    /// The decrypted raw Win32 memory buffer is guaranteed to be zeroized in place before calling `LocalFree`.
    /// The returned secret is strictly wrapped in `proxlyn_core::ProxySecret`.
    pub fn unprotect(&self, ciphertext: &[u8]) -> Result<ProxySecret, SecretError> {
        self.unprotect_with_entropy(ciphertext, None)
    }

    /// Unprotects (decrypts) the provided ciphertext bytes using DPAPI and optional entropy.
    pub fn unprotect_with_entropy(
        &self,
        ciphertext: &[u8],
        entropy: Option<&[u8]>,
    ) -> Result<ProxySecret, SecretError> {
        let data_in = CRYPT_INTEGER_BLOB {
            cbData: ciphertext.len() as u32,
            pbData: ciphertext.as_ptr() as *mut u8,
        };

        let entropy_blob = entropy.map(|e| CRYPT_INTEGER_BLOB {
            cbData: e.len() as u32,
            pbData: e.as_ptr() as *mut u8,
        });
        let p_entropy = match &entropy_blob {
            Some(b) => b as *const CRYPT_INTEGER_BLOB,
            None => core::ptr::null(),
        };

        let mut data_out = CRYPT_INTEGER_BLOB::default();
        let flags = CRYPTPROTECT_UI_FORBIDDEN;

        // SAFETY: data_in references valid ciphertext memory. data_out will be populated by CryptUnprotectData.
        let success = unsafe {
            CryptUnprotectData(
                &data_in,
                core::ptr::null_mut(),
                p_entropy,
                core::ptr::null(),
                core::ptr::null(),
                flags,
                &mut data_out,
            )
        };

        if success == 0 {
            let err = unsafe { GetLastError() };
            return Err(SecretError::DpapiError(err));
        }

        // Decrypted plaintext buffer MUST be zeroized on drop before LocalFree!
        let _guard = LocalBufferGuard::new(data_out, true);
        let plaintext_slice: &[u8] = if data_out.pbData.is_null() || data_out.cbData == 0 {
            &[]
        } else {
            // SAFETY: `pbData` is non-null and valid for `cbData` bytes as allocated by `CryptUnprotectData`.
            unsafe { slice::from_raw_parts(data_out.pbData, data_out.cbData as usize) }
        };

        let secret_str = std::str::from_utf8(plaintext_slice)
            .map_err(|e| SecretError::InvalidSecret(e.to_string()))?;

        Ok(ProxySecret::new(secret_str))
    }
}
