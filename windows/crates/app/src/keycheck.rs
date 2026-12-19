//! WinHTTP header-only API key verification and local Ollama loopback probe.
//!
//! API keys are only ever placed in HTTP request headers, never in URLs,
//! request bodies, error strings, or logs.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::PCWSTR;

/// Default timeout for key checks and loopback probes (milliseconds).
pub const DEFAULT_TIMEOUT_MS: u32 = 5_000;

/// Maximum response body size read from the local Ollama `/v1/models` endpoint.
const MAX_OLLAMA_BODY_BYTES: usize = 512 * 1024;

/// Result of a header-only API key validation request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheckResult {
    Valid { status: u16 },
    Invalid { status: u16, reason: String },
    NetworkError(String),
}

/// Configuration for a header-only API key check.
#[derive(Debug, Clone)]
pub struct KeyCheckRequest {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub use_tls: bool,
    pub header_name: String,
    pub header_value_prefix: String,
    pub timeout_ms: u32,
}

impl KeyCheckRequest {
    pub fn bearer_https(host: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port: 443,
            path: path.into(),
            use_tls: true,
            header_name: "Authorization".to_string(),
            header_value_prefix: "Bearer ".to_string(),
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

/// Format an HTTP header line without logging the secret.
pub fn format_auth_header(header_name: &str, prefix: &str, api_key: &str) -> String {
    format!("{header_name}: {prefix}{api_key}\r\n")
}

/// Return `true` if `host` refers strictly to the local loopback interface.
pub fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    matches!(h.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]")
}

/// Parse model IDs from an OpenAI-compatible `/v1/models` JSON response.
pub fn parse_ollama_model_ids(json_body: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_body).map_err(|e| format!("Invalid JSON response: {e}"))?;
    let mut ids = Vec::new();
    if let Some(arr) = value.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                if !id.is_empty() {
                    ids.push(id.to_string());
                }
            }
        }
    } else if let Some(arr) = value.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                if !name.is_empty() {
                    ids.push(name.to_string());
                }
            }
        }
    }
    Ok(ids)
}

fn to_wide_null(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Handle was returned by a WinHTTP open/connect/request call.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Execute a header-only WinHTTP GET request to validate an API key.
///
/// The API key is sent only in the configured HTTP header and never included in errors.
pub fn check_api_key(req: &KeyCheckRequest, api_key: &str) -> KeyCheckResult {
    let key = api_key.trim();
    if key.is_empty() {
        return KeyCheckResult::Invalid {
            status: 0,
            reason: "API key is empty".to_string(),
        };
    }

    let agent = to_wide_null("Freefall-Windows/0.1");
    let host = to_wide_null(&req.host);
    let verb = to_wide_null("GET");
    let path = to_wide_null(&req.path);
    let header_line = to_wide_null(&format_auth_header(
        &req.header_name,
        &req.header_value_prefix,
        key,
    ));

    // SAFETY: Standard WinHTTP synchronous call sequence with RAII handle cleanup.
    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return KeyCheckResult::NetworkError("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(h_session);

        let timeout = req.timeout_ms as i32;
        let _ = WinHttpSetTimeouts(session.0, timeout, timeout, timeout, timeout);

        let h_connect = WinHttpConnect(session.0, PCWSTR(host.as_ptr()), req.port, 0);
        if h_connect.is_null() {
            return KeyCheckResult::NetworkError("WinHttpConnect failed".to_string());
        }
        let connect = WinHttpHandle(h_connect);

        let flags = if req.use_tls {
            WINHTTP_FLAG_SECURE
        } else {
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_request = WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if h_request.is_null() {
            return KeyCheckResult::NetworkError("WinHttpOpenRequest failed".to_string());
        }
        let request = WinHttpHandle(h_request);

        let add_flags = WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE;
        let header_slice = &header_line[..header_line.len().saturating_sub(1)];
        if WinHttpAddRequestHeaders(request.0, header_slice, add_flags).is_err() {
            return KeyCheckResult::NetworkError("WinHttpAddRequestHeaders failed".to_string());
        }

        if WinHttpSendRequest(request.0, None, None, 0, 0, 0).is_err() {
            return KeyCheckResult::NetworkError("WinHttpSendRequest failed".to_string());
        }

        if WinHttpReceiveResponse(request.0, std::ptr::null_mut()).is_err() {
            return KeyCheckResult::NetworkError("WinHttpReceiveResponse failed".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast::<c_void>()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .is_err()
        {
            return KeyCheckResult::NetworkError("WinHttpQueryHeaders failed".to_string());
        }

        let status = status_code as u16;
        if (200..300).contains(&status) {
            KeyCheckResult::Valid { status }
        } else if status == 401 || status == 403 {
            KeyCheckResult::Invalid {
                status,
                reason: "Unauthorized or forbidden API key".to_string(),
            }
        } else {
            KeyCheckResult::Invalid {
                status,
                reason: format!("Unexpected HTTP status {status}"),
            }
        }
    }
}

/// Convenience helper for OpenAI-compatible Bearer token checks over HTTPS.
pub fn check_openai_compatible_key(host: &str, path: &str, api_key: &str) -> KeyCheckResult {
    let req = KeyCheckRequest::bearer_https(host, path);
    check_api_key(&req, api_key)
}

/// Probe a local Ollama instance strictly on loopback (`127.0.0.1`) at `/v1/models`.
pub fn probe_ollama_models(port: u16, timeout_ms: u32) -> Result<Vec<String>, String> {
    let agent = to_wide_null("Freefall-Windows/0.1");
    let host = to_wide_null("127.0.0.1");
    let verb = to_wide_null("GET");
    let path = to_wide_null("/v1/models");

    // SAFETY: Standard WinHTTP synchronous call sequence strictly to 127.0.0.1.
    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(h_session);

        let timeout = timeout_ms as i32;
        let _ = WinHttpSetTimeouts(session.0, timeout, timeout, timeout, timeout);

        let h_connect = WinHttpConnect(session.0, PCWSTR(host.as_ptr()), port, 0);
        if h_connect.is_null() {
            return Err("WinHttpConnect to 127.0.0.1 failed".to_string());
        }
        let connect = WinHttpHandle(h_connect);

        let h_request = WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            windows::Win32::Networking::WinHttp::WINHTTP_OPEN_REQUEST_FLAGS(0),
        );
        if h_request.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let request = WinHttpHandle(h_request);

        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|e| format!("Ollama probe failed: code {}", e.code().0))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("Ollama response failed: code {}", e.code().0))?;

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast::<c_void>()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("WinHttpQueryHeaders failed: code {}", e.code().0))?;

        if !(200..300).contains(&status_code) {
            return Err(format!("Ollama returned HTTP status {status_code}"));
        }

        let mut body = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let mut bytes_read: u32 = 0;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                chunk.len() as u32,
                &mut bytes_read,
            )
            .map_err(|e| format!("WinHttpReadData failed: code {}", e.code().0))?;
            if bytes_read == 0 {
                break;
            }
            if body.len().saturating_add(bytes_read as usize) > MAX_OLLAMA_BODY_BYTES {
                return Err("Ollama /v1/models response exceeded maximum size".to_string());
            }
            body.extend_from_slice(&chunk[..bytes_read as usize]);
        }

        let text = String::from_utf8_lossy(&body);
        parse_ollama_model_ids(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_host_validation() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("LOCALHOST"));
        assert!(is_loopback_host("::1"));
        assert!(is_loopback_host("[::1]"));
        assert!(!is_loopback_host("192.168.1.1"));
        assert!(!is_loopback_host("example.com"));
    }

    #[test]
    fn parse_ollama_openai_models_format() {
        let json = r#"{"object":"list","data":[{"id":"llama3.2:latest"},{"id":"qwen2.5:7b"}]}"#;
        let ids = parse_ollama_model_ids(json).unwrap();
        assert_eq!(ids, vec!["llama3.2:latest", "qwen2.5:7b"]);
    }

    #[test]
    fn parse_ollama_native_models_format() {
        let json = r#"{"models":[{"name":"mistral:7b"}]}"#;
        let ids = parse_ollama_model_ids(json).unwrap();
        assert_eq!(ids, vec!["mistral:7b"]);
    }

    #[test]
    fn format_auth_header_builds_valid_crlf_line() {
        let h = format_auth_header("Authorization", "Bearer ", "test-token");
        assert_eq!(h, "Authorization: Bearer test-token\r\n");
    }

    #[test]
    fn empty_key_returns_invalid_without_network() {
        let req = KeyCheckRequest::bearer_https("integrate.api.nvidia.com", "/v1/models");
        let res = check_api_key(&req, "   ");
        assert!(matches!(res, KeyCheckResult::Invalid { status: 0, .. }));
    }
}
