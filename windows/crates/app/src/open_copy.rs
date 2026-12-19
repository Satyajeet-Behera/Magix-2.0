//! Safe URL/folder/app opening (`ShellExecuteExW`) and Win32 clipboard text write.

use std::path::{Path, PathBuf};
use std::ptr;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Validated target allowed to be passed to `ShellExecuteExW`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    Url(String),
    Folder(PathBuf),
    App(String),
}

/// Validate a URL strictly allowing `http://`, `https://`, and `mailto:` schemes.
pub fn validate_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL must not be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("URL must not contain control characters".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("http://") {
        if rest.is_empty() || rest.starts_with('/') {
            return Err("HTTP URL is missing a host".to_string());
        }
        Ok(trimmed.to_string())
    } else if let Some(rest) = lower.strip_prefix("https://") {
        if rest.is_empty() || rest.starts_with('/') {
            return Err("HTTPS URL is missing a host".to_string());
        }
        Ok(trimmed.to_string())
    } else if let Some(rest) = lower.strip_prefix("mailto:") {
        if rest.trim().is_empty() {
            return Err("mailto URL is missing an address".to_string());
        }
        Ok(trimmed.to_string())
    } else {
        Err("Only http://, https://, and mailto: URL schemes are allowed".to_string())
    }
}

/// Validate that a folder path exists and is a directory.
pub fn validate_folder(path: &Path) -> Result<PathBuf, String> {
    if !path.exists() {
        return Err(format!("Folder does not exist: {}", path.display()));
    }
    if !path.is_dir() {
        return Err(format!("Path is not a directory: {}", path.display()));
    }
    Ok(path.to_path_buf())
}

/// Validate a bare application name (no paths, control chars, or shell metacharacters).
pub fn validate_app_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Application name must not be empty".to_string());
    }
    if trimmed.len() > 128 {
        return Err("Application name exceeds maximum length".to_string());
    }
    for c in trimmed.chars() {
        if c.is_control()
            || matches!(
                c,
                '\\' | '/' | '&' | '|' | ';' | '>' | '<' | '`' | '$' | '"' | '\'' | '*' | '?'
            )
        {
            return Err(format!("Disallowed character '{c}' in application name"));
        }
    }
    Ok(trimmed.to_string())
}

/// Classify and validate an arbitrary open target string.
pub fn classify_and_validate(raw: &str) -> Result<OpenTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Open target must not be empty".to_string());
    }

    // Check if it looks like a URI scheme (e.g. `https:`, `mailto:`, `javascript:`)
    // rather than a Windows drive path (`C:\...`).
    if let Some(colon_idx) = trimmed.find(':') {
        let is_windows_drive = colon_idx == 1
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed
                .as_bytes()
                .get(2)
                .is_some_and(|&b| b == b'\\' || b == b'/');
        if !is_windows_drive {
            return validate_url(trimmed).map(OpenTarget::Url);
        }
    }

    let path = Path::new(trimmed);
    if path.is_dir() {
        return validate_folder(path).map(OpenTarget::Folder);
    }

    validate_app_name(trimmed).map(OpenTarget::App)
}

fn to_wide_null(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// Safely open a validated URL (`http`/`https`/`mailto`), existing folder, or app name
/// via `ShellExecuteExW`.
pub fn safe_open(target: &str) -> Result<(), String> {
    let validated = classify_and_validate(target)?;
    let target_str = match validated {
        OpenTarget::Url(u) => u,
        OpenTarget::Folder(p) => p.to_string_lossy().into_owned(),
        OpenTarget::App(a) => a,
    };

    let verb = to_wide_null("open");
    let file = to_wide_null(&target_str);

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    // SAFETY: `verb` and `file` stay alive for the synchronous `ShellExecuteExW` call.
    unsafe {
        ShellExecuteExW(&mut info)
            .map_err(|e| format!("ShellExecuteExW failed: code {}", e.code().0))
    }
}

/// Write UTF-8 text to the Windows clipboard as `CF_UNICODETEXT`.
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    let wide = to_wide_null(text);
    let byte_len = wide.len().saturating_mul(std::mem::size_of::<u16>());

    // SAFETY: Standard Win32 clipboard ownership rules:
    // if `SetClipboardData` succeeds, the OS owns `hmem` and we must NOT free it.
    unsafe {
        OpenClipboard(None).map_err(|e| format!("OpenClipboard failed: code {}", e.code().0))?;

        if let Err(e) = EmptyClipboard() {
            let _ = CloseClipboard();
            return Err(format!("EmptyClipboard failed: code {}", e.code().0));
        }

        let hmem: HGLOBAL = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
            Ok(h) => h,
            Err(e) => {
                let _ = CloseClipboard();
                return Err(format!("GlobalAlloc failed: code {}", e.code().0));
            }
        };

        let dst = GlobalLock(hmem);
        if dst.is_null() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err("GlobalLock failed".to_string());
        }

        ptr::copy_nonoverlapping(wide.as_ptr(), dst.cast::<u16>(), wide.len());
        let _ = GlobalUnlock(hmem);

        let set_res = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hmem.0)));
        if let Err(e) = set_res {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err(format!("SetClipboardData failed: code {}", e.code().0));
        }

        CloseClipboard().map_err(|e| format!("CloseClipboard failed: code {}", e.code().0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_url_allows_only_safe_schemes() {
        assert!(validate_url("https://example.com/path?a=1").is_ok());
        assert!(validate_url("http://localhost:8080").is_ok());
        assert!(validate_url("MAILTO:user@example.com").is_ok());

        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("file:///C:/Windows/System32/cmd.exe").is_err());
        assert!(validate_url("data:text/html,<script>alert(1)</script>").is_err());
        assert!(validate_url("https://").is_err());
        assert!(validate_url("mailto:   ").is_err());
        assert!(validate_url("https://example.com\r\nInjected: 1").is_err());
    }

    #[test]
    fn validate_app_name_rejects_injection_and_paths() {
        assert_eq!(validate_app_name("notepad.exe").unwrap(), "notepad.exe");
        assert_eq!(validate_app_name("calc").unwrap(), "calc");

        assert!(validate_app_name("").is_err());
        assert!(validate_app_name("cmd.exe & whoami").is_err());
        assert!(validate_app_name("C:\\Windows\\cmd.exe").is_err());
        assert!(validate_app_name("../evil.exe").is_err());
        assert!(validate_app_name("app;rm").is_err());
    }

    #[test]
    fn classify_and_validate_routes_correctly() {
        assert!(matches!(
            classify_and_validate("https://example.com").unwrap(),
            OpenTarget::Url(_)
        ));
        assert!(matches!(
            classify_and_validate("notepad").unwrap(),
            OpenTarget::App(_)
        ));
        assert!(classify_and_validate("javascript:void(0)").is_err());
        assert!(matches!(
            classify_and_validate(std::env::temp_dir().to_str().unwrap()).unwrap(),
            OpenTarget::Folder(_)
        ));
    }
}
