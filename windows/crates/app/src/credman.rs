//! Windows Credential Manager wrapper for Magix API keys and secrets.
//!
//! All credentials are stored under the target prefix `Magix:<KEY_NAME>` as
//! generic per-machine credentials (`CRED_TYPE_GENERIC`). Secret values are
//! never logged or embedded in error strings.

use std::ptr;

use windows::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME, GetLastError};
use windows::Win32::Security::Credentials::{
    CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
    CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

/// Target name prefix used in Windows Credential Manager.
pub const TARGET_PREFIX: &str = "Magix:";

/// Legacy target prefix checked on read for backwards compatibility.
pub const LEGACY_TARGET_PREFIX: &str = "Freefall:";

/// Maximum credential blob size supported by Windows Credential Manager (512 * 5 bytes = 2560).
pub const MAX_SECRET_BYTES: usize = 2560;

/// Build the full Credential Manager target name for a logical key name.
pub fn target_name(key_name: &str) -> String {
    let trimmed = key_name.trim();
    if trimmed.starts_with(TARGET_PREFIX) {
        trimmed.to_string()
    } else {
        format!("{TARGET_PREFIX}{trimmed}")
    }
}

/// Zeroizing wrapper for in-memory secret strings that redacts itself in `Debug`.
#[derive(Clone)]
pub struct SecretValue(String);

impl SecretValue {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl Drop for SecretValue {
    fn drop(&mut self) {
        // SAFETY: We own the backing UTF-8 buffer and overwrite every byte with 0
        // before dropping. All-zero bytes are valid UTF-8.
        unsafe {
            let bytes = self.0.as_bytes_mut();
            for b in bytes {
                ptr::write_volatile(b, 0);
            }
        }
    }
}

/// Encode a Rust `&str` as a null-terminated UTF-16 vector.
fn to_wide_null(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// Save a secret under `Magix:<key_name>` in Windows Credential Manager.
pub fn save_secret(key_name: &str, secret: &str) -> Result<(), String> {
    if key_name.trim().is_empty() {
        return Err("Credential key name must not be empty".to_string());
    }
    let blob = secret.as_bytes();
    if blob.len() > MAX_SECRET_BYTES {
        return Err(format!(
            "Credential value exceeds maximum size of {MAX_SECRET_BYTES} bytes"
        ));
    }

    let target = to_wide_null(&target_name(key_name));
    let user = to_wide_null("magix");

    let mut cred = CREDENTIALW {
        Flags: CRED_FLAGS(0),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        Comment: PWSTR::null(),
        LastWritten: FILETIME::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: if blob.is_empty() {
            ptr::null_mut()
        } else {
            blob.as_ptr().cast_mut()
        },
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: ptr::null_mut(),
        TargetAlias: PWSTR::null(),
        UserName: PWSTR(user.as_ptr().cast_mut()),
    };

    // SAFETY: `target`, `user`, and `secret` remain valid for the duration of `CredWriteW`.
    unsafe {
        CredWriteW(&mut cred as *const CREDENTIALW, 0).map_err(|e| {
            format!(
                "CredWriteW failed for {}: code {}",
                target_name(key_name),
                e.code().0
            )
        })
    }
}

/// Read a secret from Windows Credential Manager.
///
/// Checks `Magix:<key_name>` first, falling back to legacy `Freefall:<key_name>`.
/// Returns `Ok(None)` if no credential exists for `key_name`.
pub fn read_secret(key_name: &str) -> Result<Option<String>, String> {
    if key_name.trim().is_empty() {
        return Ok(None);
    }
    let primary = target_name(key_name);
    if let Some(secret) = read_secret_raw(&primary)? {
        return Ok(Some(secret));
    }
    let trimmed = key_name.trim();
    if !trimmed.starts_with(TARGET_PREFIX) && !trimmed.starts_with(LEGACY_TARGET_PREFIX) {
        let legacy = format!("{LEGACY_TARGET_PREFIX}{trimmed}");
        return read_secret_raw(&legacy);
    }
    Ok(None)
}

fn read_secret_raw(full_target: &str) -> Result<Option<String>, String> {
    let target = to_wide_null(full_target);
    let mut out_ptr: *mut CREDENTIALW = ptr::null_mut();

    // SAFETY: `target` is null-terminated UTF-16 and `out_ptr` is freed via `CredFree`.
    let res = unsafe {
        CredReadW(
            PCWSTR(target.as_ptr()),
            CRED_TYPE_GENERIC,
            Some(0),
            &mut out_ptr,
        )
    };

    match res {
        Ok(()) => {
            if out_ptr.is_null() {
                return Ok(None);
            }
            // SAFETY: `CredReadW` succeeded so `out_ptr` points to a valid `CREDENTIALW`.
            let secret = unsafe {
                let cred = &*out_ptr;
                let value = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                    String::new()
                } else {
                    let slice = std::slice::from_raw_parts(
                        cred.CredentialBlob,
                        cred.CredentialBlobSize as usize,
                    );
                    String::from_utf8_lossy(slice).into_owned()
                };
                CredFree(out_ptr.cast());
                value
            };
            Ok(Some(secret))
        }
        Err(e) => {
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_NOT_FOUND || (e.code().0 as u32 & 0xFFFF) == ERROR_NOT_FOUND.0 {
                Ok(None)
            } else {
                Err(format!(
                    "CredReadW failed for {full_target}: code {}",
                    e.code().0
                ))
            }
        }
    }
}

/// Delete a secret from Windows Credential Manager.
///
/// Returns `Ok(true)` if the credential existed and was deleted, `Ok(false)` if not found.
pub fn delete_secret(key_name: &str) -> Result<bool, String> {
    if key_name.trim().is_empty() {
        return Ok(false);
    }
    let target = to_wide_null(&target_name(key_name));

    // SAFETY: `target` is a valid null-terminated UTF-16 string.
    let res = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, Some(0)) };
    match res {
        Ok(()) => Ok(true),
        Err(e) => {
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_NOT_FOUND || (e.code().0 as u32 & 0xFFFF) == ERROR_NOT_FOUND.0 {
                Ok(false)
            } else {
                Err(format!(
                    "CredDeleteW failed for {}: code {}",
                    target_name(key_name),
                    e.code().0
                ))
            }
        }
    }
}

/// Return the subset of `known_names` that currently have a saved credential.
///
/// Never returns or logs secret values.
pub fn list_saved_accounts(known_names: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for &name in known_names {
        if let Ok(Some(_)) = read_secret(name) {
            found.push(name.to_string());
        }
    }
    found
}

/// Replace all occurrences of any non-empty secret in `text` with `[REDACTED]`.
///
/// Secrets are sorted longest-first so overlapping keys do not leak trailing substrings.
pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    if text.is_empty() || secrets.is_empty() {
        return text.to_string();
    }

    let mut ordered: Vec<&str> = secrets.iter().copied().filter(|s| !s.is_empty()).collect();
    if ordered.is_empty() {
        return text.to_string();
    }
    ordered.sort_by_key(|s| std::cmp::Reverse(s.len()));
    ordered.dedup();

    let mut out = text.to_string();
    for secret in ordered {
        if out.contains(secret) {
            out = out.replace(secret, "[REDACTED]");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_name_adds_prefix_once() {
        assert_eq!(target_name("NVIDIA_API_KEY"), "Magix:NVIDIA_API_KEY");
        assert_eq!(
            target_name("Magix:NVIDIA_API_KEY"),
            "Magix:NVIDIA_API_KEY"
        );
        assert_eq!(target_name("  OPENAI_API_KEY  "), "Magix:OPENAI_API_KEY");
    }

    #[test]
    fn redact_secrets_handles_multiple_and_overlapping() {
        let log = "key=sk-1234567890abcdef and short=sk-1234 and empty=''";
        let redacted = redact_secrets(log, &["", "sk-1234", "sk-1234567890abcdef"]);
        assert!(!redacted.contains("sk-1234567890abcdef"));
        assert!(!redacted.contains("sk-1234"));
        assert_eq!(redacted, "key=[REDACTED] and short=[REDACTED] and empty=''");
    }

    #[test]
    fn redact_secrets_no_secrets_or_empty_text() {
        assert_eq!(redact_secrets("", &["abc"]), "");
        assert_eq!(redact_secrets("hello", &[]), "hello");
        assert_eq!(redact_secrets("hello", &[""]), "hello");
    }

    #[test]
    fn secret_value_debug_is_redacted() {
        let s = SecretValue::new("super-secret-token".to_string());
        assert_eq!(format!("{s:?}"), "[REDACTED]");
        assert_eq!(s.as_str(), "super-secret-token");
    }
}
