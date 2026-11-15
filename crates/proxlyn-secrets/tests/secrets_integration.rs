//! Integration tests for Windows Credential Manager and DPAPI secret stores.

use proxlyn_core::ProxySecret;
use proxlyn_secrets::{CredentialManagerStore, DpapiStore, SecretError};
use uuid::Uuid;

/// RAII cleanup guard that ensures credentials stored during tests are deleted on drop.
struct CredentialCleanupGuard {
    store: CredentialManagerStore,
    proxy_id: String,
}

impl CredentialCleanupGuard {
    fn new(store: CredentialManagerStore, proxy_id: impl Into<String>) -> Self {
        Self {
            store,
            proxy_id: proxy_id.into(),
        }
    }
}

impl Drop for CredentialCleanupGuard {
    fn drop(&mut self) {
        let _ = self.store.delete_proxy_password(&self.proxy_id);
    }
}

#[test]
fn test_credman_roundtrip_with_raii_cleanup() {
    let test_ns = format!("ProxlynTest/{}", Uuid::new_v4());
    let store = CredentialManagerStore::with_target_prefix(&test_ns);
    let proxy_id = format!("proxy-{}", Uuid::new_v4());
    let _guard = CredentialCleanupGuard::new(store.clone(), &proxy_id);

    // Initial check: not found
    let initial = store
        .get_proxy_password(&proxy_id)
        .expect("read before write should succeed");
    assert!(initial.is_none(), "credential should not exist initially");

    // Store credentials
    let original_secret = ProxySecret::new("Sup3rS3cr3t_P@ssw0rd!");
    store
        .set_proxy_password(&proxy_id, "test_admin", &original_secret)
        .expect("write credential should succeed");

    // Retrieve credentials
    let retrieved = store
        .get_proxy_password(&proxy_id)
        .expect("read credential should succeed")
        .expect("credential must exist");

    assert_eq!(retrieved.0, "test_admin");
    assert_eq!(retrieved.1.expose_secret(), "Sup3rS3cr3t_P@ssw0rd!");

    // Delete credentials
    let deleted = store
        .delete_proxy_password(&proxy_id)
        .expect("delete credential should succeed");
    assert!(deleted, "first delete should return true");

    // Subsequent read returns None
    let after_delete = store
        .get_proxy_password(&proxy_id)
        .expect("read after delete should succeed");
    assert!(after_delete.is_none(), "credential should no longer exist");

    // Subsequent delete returns false (not found)
    let second_delete = store
        .delete_proxy_password(&proxy_id)
        .expect("second delete should succeed without error");
    assert!(!second_delete, "second delete should return false");
}

#[test]
fn test_credman_not_found() {
    let test_ns = format!("ProxlynTest/{}", Uuid::new_v4());
    let store = CredentialManagerStore::with_target_prefix(&test_ns);
    let non_existent = format!("nonexistent-{}", Uuid::new_v4());

    let res = store
        .get_proxy_password(&non_existent)
        .expect("read should succeed with None");
    assert!(res.is_none());

    let del = store
        .delete_proxy_password(&non_existent)
        .expect("delete should succeed with false");
    assert!(!del);
}

#[test]
fn test_credman_update_existing() {
    let test_ns = format!("ProxlynTest/{}", Uuid::new_v4());
    let store = CredentialManagerStore::with_target_prefix(&test_ns);
    let proxy_id = format!("proxy-{}", Uuid::new_v4());
    let _guard = CredentialCleanupGuard::new(store.clone(), &proxy_id);

    // Write initial
    store
        .set_proxy_password(&proxy_id, "user_v1", &ProxySecret::new("pass_v1"))
        .expect("initial write should succeed");

    // Overwrite with v2
    store
        .set_proxy_password(&proxy_id, "user_v2", &ProxySecret::new("pass_v2_updated"))
        .expect("overwrite should succeed");

    // Verify v2
    let retrieved = store
        .get_proxy_password(&proxy_id)
        .expect("read should succeed")
        .expect("credential should exist");

    assert_eq!(retrieved.0, "user_v2");
    assert_eq!(retrieved.1.expose_secret(), "pass_v2_updated");
}

#[test]
fn test_credman_null_byte_rejection() {
    let store = CredentialManagerStore::new();

    let err1 = store.set_proxy_password("id\0null", "user", &ProxySecret::new("pass"));
    assert!(matches!(err1, Err(SecretError::InvalidSecret(_))));

    let err2 = store.set_proxy_password("id", "user\0null", &ProxySecret::new("pass"));
    assert!(matches!(err2, Err(SecretError::InvalidSecret(_))));

    let err3 = store.get_proxy_password("id\0null");
    assert!(matches!(err3, Err(SecretError::InvalidSecret(_))));

    let err4 = store.delete_proxy_password("id\0null");
    assert!(matches!(err4, Err(SecretError::InvalidSecret(_))));
}

#[test]
fn test_dpapi_protect_unprotect_roundtrip() {
    let dpapi = DpapiStore::new();
    let plaintext = "secret_dpapi_token_value_987654";

    let ciphertext = dpapi
        .protect(plaintext.as_bytes())
        .expect("protect should succeed");

    assert!(!ciphertext.is_empty());
    assert_ne!(ciphertext, plaintext.as_bytes());

    let decrypted = dpapi
        .unprotect(&ciphertext)
        .expect("unprotect should succeed");

    assert_eq!(decrypted.expose_secret(), plaintext);
}

#[test]
fn test_dpapi_protect_unprotect_unicode() {
    let dpapi = DpapiStore::new();
    let plaintext = "S3cr3t_🔒_رمز_پراکسلین_日本語";

    let ciphertext = dpapi
        .protect(plaintext.as_bytes())
        .expect("protect should succeed");

    let decrypted = dpapi
        .unprotect(&ciphertext)
        .expect("unprotect should succeed");

    assert_eq!(decrypted.expose_secret(), plaintext);
}

#[test]
fn test_dpapi_protect_unprotect_with_entropy() {
    let dpapi = DpapiStore::new();
    let plaintext = "entropy_protected_secret_data";
    let salt = b"proxlyn_session_entropy_salt_321";

    let ciphertext = dpapi
        .protect_with_entropy(plaintext.as_bytes(), Some(salt))
        .expect("protect with entropy should succeed");

    // Correct entropy succeeds
    let decrypted = dpapi
        .unprotect_with_entropy(&ciphertext, Some(salt))
        .expect("unprotect with matching entropy should succeed");
    assert_eq!(decrypted.expose_secret(), plaintext);

    // Wrong entropy fails
    let wrong_salt = b"wrong_entropy_salt_999";
    let err = dpapi.unprotect_with_entropy(&ciphertext, Some(wrong_salt));
    assert!(matches!(err, Err(SecretError::DpapiError(_))));

    // Missing entropy fails
    let err_none = dpapi.unprotect_with_entropy(&ciphertext, None);
    assert!(matches!(err_none, Err(SecretError::DpapiError(_))));
}

#[test]
fn test_dpapi_invalid_ciphertext() {
    let dpapi = DpapiStore::new();
    let invalid_ciphertext = b"this_is_not_valid_dpapi_ciphertext_blob_1234567890";

    let result = dpapi.unprotect(invalid_ciphertext);
    assert!(matches!(result, Err(SecretError::DpapiError(_))));
}

#[test]
fn test_dpapi_invalid_utf8_plaintext() {
    let dpapi = DpapiStore::new();
    // Non-UTF8 byte sequence (e.g. 0xFF, 0xFE, 0xFD)
    let raw_bytes = [0xFF, 0xFE, 0xFD];

    let ciphertext = dpapi.protect(&raw_bytes).expect("protect should succeed");

    let result = dpapi.unprotect(&ciphertext);
    assert!(matches!(result, Err(SecretError::InvalidSecret(_))));
}
