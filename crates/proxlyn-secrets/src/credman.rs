//! Windows Credential Manager persistent secret storage.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::slice;

use proxlyn_core::ProxySecret;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};
use zeroize::Zeroize;

use crate::error::SecretError;

/// RAII cleanup guard that zeroizes and frees a Win32 `CREDENTIALW` buffer on drop.
struct CredGuard(NonNull<CREDENTIALW>);

impl CredGuard {
    fn new(ptr: *mut CREDENTIALW) -> Option<Self> {
        NonNull::new(ptr).map(Self)
    }

    fn as_ref(&self) -> &CREDENTIALW {
        // SAFETY: `self.0` is a valid, non-null pointer allocated by `CredReadW`
        // and remains live for the lifetime of `&self` until `Drop` calls `CredFree`.
        unsafe { self.0.as_ref() }
    }
}

impl Drop for CredGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid, uniquely owned pointer returned by `CredReadW`.
        // Zeroize the credential blob in-place before releasing the allocation with `CredFree`.
        unsafe {
            let cred = self.0.as_mut();
            if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
                let slice = slice::from_raw_parts_mut(
                    cred.CredentialBlob,
                    cred.CredentialBlobSize as usize,
                );
                slice.zeroize();
            }
            CredFree(self.0.as_ptr() as *const c_void);
        }
    }
}

/// Persistent credential store backed by the Windows Credential Manager (`wincred.h`).
///
/// Stores generic credentials under the target prefix `Proxlyn/proxy/<proxy-id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialManagerStore {
    target_prefix: String,
}

impl Default for CredentialManagerStore {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialManagerStore {
    /// Creates a new `CredentialManagerStore` with the default target prefix (`"Proxlyn/proxy"`).
    pub fn new() -> Self {
        Self::with_target_prefix("Proxlyn/proxy")
    }

    /// Creates a new `CredentialManagerStore` with a custom target prefix.
    ///
    /// Useful for test isolation (e.g. `ProxlynTest/<uuid>`).
    pub fn with_target_prefix(prefix: impl Into<String>) -> Self {
        Self {
            target_prefix: prefix.into(),
        }
    }

    /// Returns the configured target prefix.
    pub fn target_prefix(&self) -> &str {
        &self.target_prefix
    }

    /// Constructs the full target name for a given proxy identifier.
    pub fn target_name(&self, proxy_id: &str) -> String {
        format!("{}/{}", self.target_prefix, proxy_id)
    }

    /// Writes or updates credentials for the given `proxy_id`.
    ///
    /// Stored with persistence `CRED_PERSIST_LOCAL_MACHINE` and type `CRED_TYPE_GENERIC`.
    pub fn set_proxy_password(
        &self,
        proxy_id: &str,
        username: &str,
        password: &ProxySecret,
    ) -> Result<(), SecretError> {
        if proxy_id.contains('\0') {
            return Err(SecretError::InvalidSecret(
                "proxy_id contains null byte".to_string(),
            ));
        }
        if username.contains('\0') {
            return Err(SecretError::InvalidSecret(
                "username contains null byte".to_string(),
            ));
        }

        let target = self.target_name(proxy_id);
        let target_w: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
        let username_w: Vec<u16> = username.encode_utf16().chain(std::iter::once(0)).collect();
        let secret_bytes = password.expose_secret().as_bytes();

        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target_w.as_ptr() as *mut u16,
            UserName: username_w.as_ptr() as *mut u16,
            CredentialBlobSize: secret_bytes.len() as u32,
            CredentialBlob: secret_bytes.as_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };

        // SAFETY: cred references valid UTF-16 target and username buffers and secret_bytes
        // slice that remain alive and valid for the duration of CredWriteW.
        let success = unsafe { CredWriteW(&cred, 0) };
        if success == 0 {
            let err = unsafe { GetLastError() };
            return Err(SecretError::CredManError(err));
        }

        Ok(())
    }

    /// Reads credentials for the given `proxy_id`.
    ///
    /// Returns `Ok(Some((username, password)))` if found, or `Ok(None)` if `ERROR_NOT_FOUND`.
    /// Raw Win32 credential buffers are guaranteed to be zeroized in-place before freeing.
    pub fn get_proxy_password(
        &self,
        proxy_id: &str,
    ) -> Result<Option<(String, ProxySecret)>, SecretError> {
        if proxy_id.contains('\0') {
            return Err(SecretError::InvalidSecret(
                "proxy_id contains null byte".to_string(),
            ));
        }

        let target = self.target_name(proxy_id);
        let target_w: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();

        let mut cred_ptr: *mut CREDENTIALW = core::ptr::null_mut();

        // SAFETY: target_w is a valid null-terminated UTF-16 string. cred_ptr will be allocated
        // by CredReadW on success and must be freed with CredFree.
        let success = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };

        if success == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err(SecretError::CredManError(err));
        }

        if cred_ptr.is_null() {
            return Err(SecretError::InvalidSecret(
                "CredReadW succeeded but returned a null credential pointer".to_string(),
            ));
        }

        // Wrap cred_ptr in CredGuard to ensure in-place zeroization and CredFree on all exit paths.
        let guard = CredGuard::new(cred_ptr).ok_or_else(|| {
            SecretError::InvalidSecret(
                "CredReadW succeeded but returned a null credential pointer".to_string(),
            )
        })?;

        let cred = guard.as_ref();

        let username = if cred.UserName.is_null() {
            String::new()
        } else {
            let mut len = 0;
            while unsafe { *cred.UserName.add(len) } != 0 {
                len += 1;
            }
            let slice = unsafe { slice::from_raw_parts(cred.UserName, len) };
            String::from_utf16(slice).map_err(|e| SecretError::InvalidSecret(e.to_string()))?
        };

        let password = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            ProxySecret::new("")
        } else {
            let blob_len = cred.CredentialBlobSize as usize;
            let blob_slice = unsafe { slice::from_raw_parts(cred.CredentialBlob, blob_len) };
            let secret_str = std::str::from_utf8(blob_slice)
                .map_err(|e| SecretError::InvalidSecret(e.to_string()))?;
            ProxySecret::new(secret_str)
        };

        Ok(Some((username, password)))
    }

    /// Deletes credentials for the given `proxy_id`.
    ///
    /// Returns `Ok(true)` if deleted, or `Ok(false)` if the credential was not found (`ERROR_NOT_FOUND`).
    pub fn delete_proxy_password(&self, proxy_id: &str) -> Result<bool, SecretError> {
        if proxy_id.contains('\0') {
            return Err(SecretError::InvalidSecret(
                "proxy_id contains null byte".to_string(),
            ));
        }

        let target = self.target_name(proxy_id);
        let target_w: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();

        // SAFETY: target_w is a valid null-terminated UTF-16 string.
        let success = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };

        if success == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(false);
            }
            return Err(SecretError::CredManError(err));
        }

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cred_guard_rejects_null_pointer() {
        assert!(CredGuard::new(core::ptr::null_mut()).is_none());
    }
}
