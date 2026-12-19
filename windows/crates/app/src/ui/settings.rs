//! 7-pane Settings state & Win32 window:
//! General, Voice, Models, Safety, Shortcuts, Privacy (with excluded apps), About (with Diagnostic Report).

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, HMENU, SW_SHOW, ShowWindow, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_VISIBLE,
};
use windows::core::{PCWSTR, Result};

use super::{APP_NAME, AppMode, CLASS_SETTINGS, to_wide_null};

/// The 7 Settings navigation panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SettingsPane {
    #[default]
    General,
    Voice,
    Models,
    Safety,
    Shortcuts,
    Privacy,
    About,
}

impl SettingsPane {
    pub const ALL: [SettingsPane; 7] = [
        SettingsPane::General,
        SettingsPane::Voice,
        SettingsPane::Models,
        SettingsPane::Safety,
        SettingsPane::Shortcuts,
        SettingsPane::Privacy,
        SettingsPane::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsPane::General => "General",
            SettingsPane::Voice => "Voice",
            SettingsPane::Models => "Models",
            SettingsPane::Safety => "Safety",
            SettingsPane::Shortcuts => "Shortcuts",
            SettingsPane::Privacy => "Privacy",
            SettingsPane::About => "About",
        }
    }
}

/// Persistent settings backing the 7 panes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsState {
    pub active_pane: SettingsPane,
    // General
    pub start_at_login: bool,
    pub default_mode: AppMode,
    pub show_overlay_drop: bool,
    // Voice
    pub voice_enabled: bool,
    pub selected_mic: String,
    pub wake_mode: String,
    // Models
    pub active_provider: String,
    pub active_model: String,
    pub ollama_endpoint: String,
    // Safety
    pub confirm_drive_actions: bool,
    pub esc_esc_kill_switch: bool,
    // Shortcuts
    pub toggle_box_hotkey: String,
    pub stop_hotkey: String,
    // Privacy
    pub excluded_apps: Vec<String>,
    pub mask_password_fields: bool,
    pub hold_on_secure_desktop: bool,
    // About
    pub version: String,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            active_pane: SettingsPane::General,
            start_at_login: false,
            default_mode: AppMode::DryRun,
            show_overlay_drop: true,
            voice_enabled: true,
            selected_mic: "Default Microphone".to_string(),
            wake_mode: "Push-to-talk".to_string(),
            active_provider: "nvidia".to_string(),
            active_model: "default".to_string(),
            ollama_endpoint: "http://127.0.0.1:11434".to_string(),
            confirm_drive_actions: true,
            esc_esc_kill_switch: true,
            toggle_box_hotkey: "Alt+Space".to_string(),
            stop_hotkey: "Esc Esc".to_string(),
            excluded_apps: vec![
                "1password".to_string(),
                "bitwarden".to_string(),
                "keepass".to_string(),
                "keepassxc".to_string(),
                "dashlane".to_string(),
                "lastpass".to_string(),
            ],
            mask_password_fields: true,
            hold_on_secure_desktop: true,
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

impl SettingsState {
    pub fn add_excluded_app(&mut self, name: &str) -> bool {
        let normalized = name.trim().to_ascii_lowercase();
        if normalized.is_empty() || self.excluded_apps.iter().any(|a| a == &normalized) {
            return false;
        }
        self.excluded_apps.push(normalized);
        true
    }

    pub fn remove_excluded_app(&mut self, name: &str) -> bool {
        let normalized = name.trim().to_ascii_lowercase();
        let before = self.excluded_apps.len();
        self.excluded_apps.retain(|a| a != &normalized);
        self.excluded_apps.len() != before
    }

    /// Formats a redacted diagnostic report suitable for copying to the clipboard.
    pub fn format_diagnostic_report(&self) -> String {
        format!(
            "{APP_NAME} Diagnostic Report\n\
             Version: {}\n\
             OS: Windows\n\
             Default mode: {}\n\
             Provider: {} ({})\n\
             Voice enabled: {}\n\
             Password masking: {}\n\
             Secure desktop hold: {}\n\
             Esc Esc kill switch: {}\n\
             Excluded apps count: {}\n",
            self.version,
            self.default_mode.display_name(),
            self.active_provider,
            self.active_model,
            self.voice_enabled,
            self.mask_password_fields,
            self.hold_on_secure_desktop,
            self.esc_esc_kill_switch,
            self.excluded_apps.len(),
        )
    }
}

/// Child control IDs for the Settings Win32 window.
pub mod ctrl_id {
    pub const NAV_BASE: i32 = 4000;
    pub const PANE_TITLE: i32 = 4020;
    pub const PANE_BODY: i32 = 4021;
    pub const DIAGNOSTIC_REPORT_BTN: i32 = 4090;
}

/// Minimal Win32 window host for the 7-pane Settings dialog.
pub struct SettingsWindow {
    pub hwnd: HWND,
}

impl SettingsWindow {
    pub fn create(state: &SettingsState) -> Result<Self> {
        let class = to_wide_null(CLASS_SETTINGS);
        let title = to_wide_null(&format!("{APP_NAME} Settings"));
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                220,
                150,
                680,
                480,
                None,
                None,
                None,
                None,
            )?
        };
        super::apply_hud_window_chrome(hwnd);

        // Left navigation rail (7 panes).
        for (idx, pane) in SettingsPane::ALL.iter().enumerate() {
            let label = if *pane == state.active_pane {
                format!("▸ {}", pane.label())
            } else {
                pane.label().to_string()
            };
            create_control(
                hwnd,
                "BUTTON",
                &label,
                ctrl_id::NAV_BASE + idx as i32,
                16,
                20 + (idx as i32) * 38,
                148,
                32,
            )?;
        }

        // Right pane content header + body.
        create_control(
            hwnd,
            "STATIC",
            state.active_pane.label(),
            ctrl_id::PANE_TITLE,
            184,
            22,
            460,
            28,
        )?;
        let body = match state.active_pane {
            SettingsPane::Privacy => {
                format!("Excluded apps:\n{}", state.excluded_apps.join(", "))
            }
            SettingsPane::About => state.format_diagnostic_report(),
            other => format!("Configure {} settings for {APP_NAME}.", other.label()),
        };
        create_control(hwnd, "STATIC", &body, ctrl_id::PANE_BODY, 184, 58, 460, 310)?;
        create_control(
            hwnd,
            "BUTTON",
            "Copy Diagnostic Report",
            ctrl_id::DIAGNOSTIC_REPORT_BTN,
            184,
            384,
            190,
            32,
        )?;

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        Ok(Self { hwnd })
    }
}

fn create_control(
    parent: HWND,
    class_name: &str,
    text: &str,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<HWND> {
    let cls = to_wide_null(class_name);
    let txt = to_wide_null(text);
    unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(txt.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            x,
            y,
            w,
            h,
            Some(parent),
            Some(HMENU(id as *mut _)),
            None,
            None,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_has_seven_panes_and_diagnostic_report() {
        assert_eq!(SettingsPane::ALL.len(), 7);
        let mut s = SettingsState::default();
        assert!(s.add_excluded_app("MyBankApp"));
        assert!(!s.add_excluded_app("mybankapp"));
        assert!(s.remove_excluded_app("MyBankApp"));

        let report = s.format_diagnostic_report();
        assert!(report.contains("Magix Diagnostic Report"));
        assert!(report.contains("Password masking: true"));
        assert!(report.contains("Esc Esc kill switch: true"));
    }
}
