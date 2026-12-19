//! Privacy masking, sensitive app exclusions, Secure Desktop check, and
//! elevated-window (UIPI) detection for Freefall on Windows.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

/// Pixel format for 32-bit packed frame buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba,
    Bgra,
}

/// Default process/window substrings excluded from capture and blacked out.
pub const DEFAULT_EXCLUDED_APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "dashlane",
    "lastpass",
    "enpass",
    "authy",
    "banking",
    "chase",
    "wellsfargo",
    "citibank",
    "bankofamerica",
    "capitalone",
    "paypal",
    "robinhood",
    "fidelity",
    "schwab",
    "vanguard",
];

/// Holds cached UIA password field rectangles and blacks them out in captured frames.
///
/// Each rectangle is `[left, top, width, height]` in pixel coordinates.
#[derive(Debug, Clone, Default)]
pub struct SecureFieldMask {
    rects: Vec<[i32; 4]>,
}

impl SecureFieldMask {
    pub fn new() -> Self {
        Self { rects: Vec::new() }
    }

    pub fn with_rects(rects: Vec<[i32; 4]>) -> Self {
        Self { rects }
    }

    /// Convert a `[left, top, right, bottom]` rectangle into `[left, top, width, height]`.
    pub fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> [i32; 4] {
        [left, top, (right - left).max(0), (bottom - top).max(0)]
    }

    /// Replace all cached password field rectangles.
    pub fn set_rects(&mut self, rects: Vec<[i32; 4]>) {
        self.rects = rects;
    }

    /// Clear all cached password field rectangles.
    pub fn clear(&mut self) {
        self.rects.clear();
    }

    /// Borrow the currently cached rectangles.
    pub fn rects(&self) -> &[[i32; 4]] {
        &self.rects
    }

    /// Paint solid opaque black over every cached rectangle in a 32-bit RGBA/BGRA buffer.
    ///
    /// Returns the number of pixels blacked out.
    pub fn mask_buffer(
        &self,
        pixels: &mut [u8],
        width: usize,
        height: usize,
        stride: usize,
        _format: PixelFormat,
    ) -> usize {
        if self.rects.is_empty() || width == 0 || height == 0 || stride < width.saturating_mul(4) {
            return 0;
        }
        let mut masked_pixels = 0usize;
        for &[x, y, w, h] in &self.rects {
            if w <= 0 || h <= 0 {
                continue;
            }
            let x0 = x.max(0) as usize;
            let y0 = y.max(0) as usize;
            let x1 = (x.saturating_add(w).max(0) as usize).min(width);
            let y1 = (y.saturating_add(h).max(0) as usize).min(height);
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            for row in y0..y1 {
                let row_start = row.saturating_mul(stride);
                if row_start >= pixels.len() {
                    break;
                }
                for col in x0..x1 {
                    let idx = row_start + col * 4;
                    if idx + 3 < pixels.len() {
                        // Solid black has R=0, G=0, B=0, A=255 in both RGBA and BGRA.
                        pixels[idx] = 0;
                        pixels[idx + 1] = 0;
                        pixels[idx + 2] = 0;
                        pixels[idx + 3] = 255;
                        masked_pixels += 1;
                    }
                }
            }
        }
        masked_pixels
    }
}

/// Manages default + user-supplied sensitive app exclusions.
#[derive(Debug, Clone)]
pub struct AppExclusionList {
    defaults: Vec<String>,
    custom: Vec<String>,
}

impl Default for AppExclusionList {
    fn default() -> Self {
        Self {
            defaults: DEFAULT_EXCLUDED_APPS
                .iter()
                .map(|s| s.to_ascii_lowercase())
                .collect(),
            custom: Vec::new(),
        }
    }
}

impl AppExclusionList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_custom(custom: impl IntoIterator<Item = String>) -> Self {
        let mut list = Self::default();
        for entry in custom {
            list.add_custom(entry);
        }
        list
    }

    /// Add a custom exclusion pattern (case-insensitive substring match).
    pub fn add_custom(&mut self, entry: impl Into<String>) {
        let normalized = entry.into().trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return;
        }
        if !self.defaults.contains(&normalized) && !self.custom.contains(&normalized) {
            self.custom.push(normalized);
        }
    }

    /// Remove a custom exclusion entry. Returns `true` if removed.
    pub fn remove_custom(&mut self, entry: &str) -> bool {
        let normalized = entry.trim().to_ascii_lowercase();
        if let Some(pos) = self.custom.iter().position(|x| x == &normalized) {
            self.custom.remove(pos);
            true
        } else {
            false
        }
    }

    /// Return all active exclusion patterns (defaults + custom).
    pub fn all_entries(&self) -> Vec<String> {
        let mut out = self.defaults.clone();
        out.extend(self.custom.iter().cloned());
        out
    }

    /// Return only user-supplied custom exclusion entries.
    pub fn custom_entries(&self) -> &[String] {
        &self.custom
    }

    /// Check whether a process name or window title matches an exclusion rule.
    pub fn matched_rule(&self, process_name: &str, window_title: &str) -> Option<&str> {
        let proc_lower = process_name.to_ascii_lowercase();
        let title_lower = window_title.to_ascii_lowercase();

        for rule in self.defaults.iter().chain(self.custom.iter()) {
            if proc_lower.contains(rule.as_str()) || title_lower.contains(rule.as_str()) {
                return Some(rule.as_str());
            }
        }
        None
    }

    /// Return `true` if the process or window title should be excluded from capture.
    pub fn is_excluded(&self, process_name: &str, window_title: &str) -> bool {
        self.matched_rule(process_name, window_title).is_some()
    }

    /// Black out the entire frame buffer to solid opaque black.
    pub fn blackout_frame(
        pixels: &mut [u8],
        width: usize,
        height: usize,
        stride: usize,
        _format: PixelFormat,
    ) {
        if width == 0 || height == 0 || stride < width.saturating_mul(4) {
            return;
        }
        for row in 0..height {
            let row_start = row.saturating_mul(stride);
            if row_start >= pixels.len() {
                break;
            }
            for col in 0..width {
                let idx = row_start + col * 4;
                if idx + 3 < pixels.len() {
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 255;
                }
            }
        }
    }

    /// Black out `pixels` if the given process or window title is excluded.
    ///
    /// Returns `true` if the frame was blacked out.
    pub fn blackout_if_excluded(
        &self,
        process_name: &str,
        window_title: &str,
        pixels: &mut [u8],
        width: usize,
        height: usize,
        stride: usize,
        format: PixelFormat,
    ) -> bool {
        if self.is_excluded(process_name, window_title) {
            Self::blackout_frame(pixels, width, height, stride, format);
            true
        } else {
            false
        }
    }
}

/// Outcome of the Windows Secure Desktop check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopCheckResult {
    /// Interactive `Default` desktop is active.
    Normal,
    /// Capture must be held (`frames_held`) with this reason string.
    SecureDesktop(String),
}

// Raw user32 FFI to avoid adding Win32_System_StationsAndDesktops to Cargo.toml.
const DESKTOP_READOBJECTS: u32 = 0x0001;
const UOI_NAME: i32 = 2;

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenInputDesktop(dw_flags: u32, f_inherit: i32, dw_desired_access: u32) -> *mut c_void;
    fn CloseDesktop(h_desktop: *mut c_void) -> i32;
    fn GetUserObjectInformationW(
        h_obj: *mut c_void,
        n_index: i32,
        pv_info: *mut c_void,
        n_length: u32,
        lpn_length_needed: *mut u32,
    ) -> i32;
}

/// Inspect the active input desktop and fail closed if it is not `"Default"`.
pub fn check_desktop() -> DesktopCheckResult {
    // SAFETY: Standard Win32 user32 calls; handle is always closed before returning.
    unsafe {
        let hdesk = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if hdesk.is_null() {
            return DesktopCheckResult::SecureDesktop("open_input_desktop_failed".to_string());
        }

        let mut buf = [0u16; 128];
        let mut needed: u32 = 0;
        let ok = GetUserObjectInformationW(
            hdesk,
            UOI_NAME,
            buf.as_mut_ptr().cast::<c_void>(),
            (buf.len() * size_of::<u16>()) as u32,
            &mut needed,
        );
        let _ = CloseDesktop(hdesk);

        if ok == 0 {
            return DesktopCheckResult::SecureDesktop("desktop_name_unavailable".to_string());
        }

        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let name = String::from_utf16_lossy(&buf[..len]);
        if name.eq_ignore_ascii_case("default") {
            DesktopCheckResult::Normal
        } else {
            DesktopCheckResult::SecureDesktop(format!("desktop:{name}"))
        }
    }
}

/// Returns `true` if a Secure Desktop (UAC, Winlogon, Lock screen) is active
/// or if the check cannot confirm the `Default` desktop (fail-closed).
pub fn is_secure_desktop() -> bool {
    !matches!(check_desktop(), DesktopCheckResult::Normal)
}

/// Check whether the owning process of `hwnd_raw` is running elevated (Admin).
///
/// Used to surface UIPI Admin-window warnings when input injection would be blocked.
pub fn is_elevated_window(hwnd_raw: isize) -> Result<bool, String> {
    if hwnd_raw == 0 {
        return Err("Window handle is null".to_string());
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    let mut pid: u32 = 0;
    // SAFETY: `GetWindowThreadProcessId` writes to valid local `pid`.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return Err("Could not resolve window process ID".to_string());
    }

    // SAFETY: Handles opened below are explicitly closed before return.
    unsafe {
        let hproc: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .map_err(|e| format!("OpenProcess failed for pid {pid}: code {}", e.code().0))?;

        let mut htoken = HANDLE::default();
        let token_res = OpenProcessToken(hproc, TOKEN_QUERY, &mut htoken);
        if let Err(e) = token_res {
            let _ = CloseHandle(hproc);
            return Err(format!(
                "OpenProcessToken failed for pid {pid}: code {}",
                e.code().0
            ));
        }

        let mut elevation = TOKEN_ELEVATION::default();
        let mut return_len: u32 = 0;
        let info_res = GetTokenInformation(
            htoken,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut return_len,
        );

        let _ = CloseHandle(htoken);
        let _ = CloseHandle(hproc);

        info_res.map_err(|e| {
            format!(
                "GetTokenInformation(TokenElevation) failed for pid {pid}: code {}",
                e.code().0
            )
        })?;

        Ok(elevation.TokenIsElevated != 0)
    }
}

/// Convenience helper returning `true` when the window is elevated or access is denied (UIPI).
pub fn is_elevated_or_protected_window(hwnd_raw: isize) -> bool {
    match is_elevated_window(hwnd_raw) {
        Ok(elevated) => elevated,
        Err(msg) => msg.contains(&format!("{}", ERROR_ACCESS_DENIED.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_field_mask_blacks_out_rgba_and_bgra() {
        let width = 4;
        let height = 4;
        let stride = width * 4;
        let mut buf = vec![200u8; stride * height];

        let mask = SecureFieldMask::with_rects(vec![[1, 1, 2, 2]]);
        let count = mask.mask_buffer(&mut buf, width, height, stride, PixelFormat::Bgra);
        assert_eq!(count, 4);

        // Inside rect (1,1) is solid opaque black
        let inside = (1 * stride) + (1 * 4);
        assert_eq!(&buf[inside..inside + 4], &[0, 0, 0, 255]);

        // Outside rect (0,0) untouched
        assert_eq!(&buf[0..4], &[200, 200, 200, 200]);
    }

    #[test]
    fn secure_field_mask_clamps_out_of_bounds_rects() {
        let width = 3;
        let height = 3;
        let stride = 16; // padded stride > width * 4
        let mut buf = vec![128u8; stride * height];

        let mask = SecureFieldMask::with_rects(vec![[-2, -2, 4, 4], [10, 10, 5, 5]]);
        let count = mask.mask_buffer(&mut buf, width, height, stride, PixelFormat::Rgba);
        assert_eq!(count, 4); // (0,0), (1,0), (0,1), (1,1)
    }

    #[test]
    fn secure_field_mask_from_ltrb_converts_cleanly() {
        assert_eq!(SecureFieldMask::from_ltrb(10, 20, 50, 45), [10, 20, 40, 25]);
        assert_eq!(SecureFieldMask::from_ltrb(50, 45, 10, 20), [50, 45, 0, 0]);
    }

    #[test]
    fn app_exclusion_list_matches_defaults_and_custom() {
        let mut list = AppExclusionList::new();
        assert!(list.is_excluded("1Password.exe", "Vault"));
        assert!(list.is_excluded("chrome.exe", "Bitwarden Web Vault"));
        assert!(list.is_excluded("KeePassXC.exe", ""));
        assert!(list.is_excluded("edge.exe", "My Chase Banking Portal"));
        assert!(!list.is_excluded("notepad.exe", "notes.txt"));

        list.add_custom("SecretTool");
        assert!(list.is_excluded("secrettool.exe", "Dashboard"));
        assert_eq!(list.custom_entries(), &["secrettool".to_string()]);
        assert!(list.remove_custom("SECRETTOOL"));
        assert!(!list.is_excluded("secrettool.exe", "Dashboard"));
    }

    #[test]
    fn app_exclusion_blackout_if_excluded_works() {
        let list = AppExclusionList::new();
        let mut frame = vec![255u8; 4 * 2 * 2];
        assert!(!list.blackout_if_excluded("notepad.exe", "hi", &mut frame, 2, 2, 8, PixelFormat::Rgba));
        assert_eq!(frame[0], 255);

        assert!(list.blackout_if_excluded("keepass.exe", "db", &mut frame, 2, 2, 8, PixelFormat::Rgba));
        assert_eq!(&frame[0..4], &[0, 0, 0, 255]);
    }
}
