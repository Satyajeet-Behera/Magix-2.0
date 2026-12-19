//! 5-step Onboarding state machine and Win32 window:
//! 1. First look
//! 2. CLI agents
//! 3. 7 providers (NVIDIA default)
//! 4. Disclosure + Privacy / Excluded apps
//! 5. Permissions / Voice / Startup (HKCU Run toggle)

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, HMENU, SW_SHOW, ShowWindow, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU,
    WS_VISIBLE,
};
use windows::core::{PCWSTR, Result};

use super::{APP_NAME, CLASS_ONBOARDING, to_wide_null};

pub const HKCU_RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const HKCU_RUN_VALUE: &str = "Magix";

/// Ordered 5-step onboarding wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OnboardingStep {
    #[default]
    FirstLook,
    CliAgents,
    Providers,
    DisclosurePrivacy,
    PermissionsVoiceStartup,
}

impl OnboardingStep {
    pub const ALL: [OnboardingStep; 5] = [
        OnboardingStep::FirstLook,
        OnboardingStep::CliAgents,
        OnboardingStep::Providers,
        OnboardingStep::DisclosurePrivacy,
        OnboardingStep::PermissionsVoiceStartup,
    ];

    pub fn index(self) -> usize {
        match self {
            OnboardingStep::FirstLook => 0,
            OnboardingStep::CliAgents => 1,
            OnboardingStep::Providers => 2,
            OnboardingStep::DisclosurePrivacy => 3,
            OnboardingStep::PermissionsVoiceStartup => 4,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            OnboardingStep::FirstLook => "First look",
            OnboardingStep::CliAgents => "CLI agents",
            OnboardingStep::Providers => "Model providers",
            OnboardingStep::DisclosurePrivacy => "Disclosure & privacy",
            OnboardingStep::PermissionsVoiceStartup => "Permissions & startup",
        }
    }

    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }

    pub fn prev(self) -> Option<Self> {
        self.index().checked_sub(1).and_then(|i| Self::ALL.get(i).copied())
    }
}

/// Model provider option shown in Step 3 (NVIDIA is the default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderOption {
    pub id: String,
    pub display_name: String,
    pub requires_api_key: bool,
    pub is_default: bool,
}

/// The 7 built-in providers with NVIDIA as default.
pub fn default_providers() -> Vec<ProviderOption> {
    vec![
        ProviderOption {
            id: "nvidia".to_string(),
            display_name: "NVIDIA NIM".to_string(),
            requires_api_key: true,
            is_default: true,
        },
        ProviderOption {
            id: "anthropic".to_string(),
            display_name: "Anthropic".to_string(),
            requires_api_key: true,
            is_default: false,
        },
        ProviderOption {
            id: "openai".to_string(),
            display_name: "OpenAI".to_string(),
            requires_api_key: true,
            is_default: false,
        },
        ProviderOption {
            id: "gemini".to_string(),
            display_name: "Google Gemini".to_string(),
            requires_api_key: true,
            is_default: false,
        },
        ProviderOption {
            id: "openrouter".to_string(),
            display_name: "OpenRouter".to_string(),
            requires_api_key: true,
            is_default: false,
        },
        ProviderOption {
            id: "ollama".to_string(),
            display_name: "Ollama (Local)".to_string(),
            requires_api_key: false,
            is_default: false,
        },
        ProviderOption {
            id: "custom".to_string(),
            display_name: "Custom OpenAI-Compatible".to_string(),
            requires_api_key: false,
            is_default: false,
        },
    ]
}

/// Pure state machine backing the onboarding wizard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingState {
    pub step: OnboardingStep,
    pub detected_cli_agents: Vec<String>,
    pub use_cli_agents: bool,
    pub providers: Vec<ProviderOption>,
    pub selected_provider: String,
    pub provider_key_configured: bool,
    pub disclosure_accepted: bool,
    pub excluded_apps: Vec<String>,
    pub voice_enabled: bool,
    pub start_at_login: bool,
    pub completed: bool,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            step: OnboardingStep::FirstLook,
            detected_cli_agents: Vec::new(),
            use_cli_agents: false,
            providers: default_providers(),
            selected_provider: "nvidia".to_string(),
            provider_key_configured: false,
            disclosure_accepted: false,
            excluded_apps: vec![
                "1password".to_string(),
                "bitwarden".to_string(),
                "keepass".to_string(),
                "keepassxc".to_string(),
                "dashlane".to_string(),
                "lastpass".to_string(),
            ],
            voice_enabled: true,
            start_at_login: false,
            completed: false,
        }
    }
}

impl OnboardingState {
    pub fn selected_provider_option(&self) -> Option<&ProviderOption> {
        self.providers.iter().find(|p| p.id == self.selected_provider)
    }

    /// Gate check deciding whether the user may advance past the current step.
    pub fn can_advance(&self) -> bool {
        match self.step {
            OnboardingStep::FirstLook => true,
            OnboardingStep::CliAgents => true,
            OnboardingStep::Providers => {
                match self.selected_provider_option() {
                    Some(p) if !p.requires_api_key => true,
                    Some(_) => self.provider_key_configured || self.use_cli_agents,
                    None => false,
                }
            }
            OnboardingStep::DisclosurePrivacy => self.disclosure_accepted,
            OnboardingStep::PermissionsVoiceStartup => true,
        }
    }

    /// Moves forward one step if the current step's gate is satisfied.
    pub fn advance(&mut self) -> bool {
        if !self.can_advance() {
            return false;
        }
        if let Some(next) = self.step.next() {
            self.step = next;
            true
        } else {
            self.completed = true;
            true
        }
    }

    /// Moves backward one step.
    pub fn back(&mut self) -> bool {
        if let Some(prev) = self.step.prev() {
            self.step = prev;
            true
        } else {
            false
        }
    }
}

/// Child control IDs for the Onboarding Win32 window.
pub mod ctrl_id {
    pub const TITLE: i32 = 3001;
    pub const BODY: i32 = 3002;
    pub const BACK_BTN: i32 = 3010;
    pub const NEXT_BTN: i32 = 3011;
    pub const STARTUP_TOGGLE: i32 = 3020;
    pub const DISCLOSURE_CHECK: i32 = 3021;
}

/// Adds or removes the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Magix` entry.
pub fn set_start_at_login(enabled: bool, exe_path: &str) -> Result<()> {
    let subkey = to_wide_null(HKCU_RUN_SUBKEY);
    let value_name = to_wide_null(HKCU_RUN_VALUE);
    let mut hkey = HKEY::default();

    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        )
        .ok()?;

        let res = if enabled {
            let quoted = format!("\"{exe_path}\"");
            let data = to_wide_null(&quoted);
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), Some(0), REG_SZ, Some(bytes)).ok()
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res
    }
}

/// Checks whether Magix is registered to start at login in HKCU Run.
pub fn is_start_at_login_enabled() -> bool {
    let subkey = to_wide_null(HKCU_RUN_SUBKEY);
    let value_name = to_wide_null(HKCU_RUN_VALUE);
    let mut hkey = HKEY::default();

    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            None,
            None,
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

/// Minimal Win32 window host for the Onboarding wizard.
pub struct OnboardingWindow {
    pub hwnd: HWND,
}

impl OnboardingWindow {
    pub fn create(state: &OnboardingState) -> Result<Self> {
        let class = to_wide_null(CLASS_ONBOARDING);
        let title = to_wide_null(&format!("{APP_NAME} Setup"));
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                200,
                140,
                620,
                460,
                None,
                None,
                None,
                None,
            )?
        };
        super::apply_hud_window_chrome(hwnd);

        let header = format!(
            "Step {} of {}: {}",
            state.step.index() + 1,
            OnboardingStep::ALL.len(),
            state.step.title()
        );
        create_static(hwnd, &header, ctrl_id::TITLE, 24, 20, 560, 28)?;
        let summary = format!(
            "Provider: {}  •  Excluded apps: {}  •  Start at login: {}",
            state.selected_provider,
            state.excluded_apps.len(),
            if state.start_at_login { "On" } else { "Off" }
        );
        create_static(hwnd, &summary, ctrl_id::BODY, 24, 60, 560, 280)?;
        create_button(hwnd, "Back", ctrl_id::BACK_BTN, 380, 368, 90, 32)?;
        create_button(hwnd, "Next", ctrl_id::NEXT_BTN, 484, 368, 90, 32)?;

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        Ok(Self { hwnd })
    }
}

fn create_static(parent: HWND, text: &str, id: i32, x: i32, y: i32, w: i32, h: i32) -> Result<HWND> {
    let cls = to_wide_null("STATIC");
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

fn create_button(parent: HWND, text: &str, id: i32, x: i32, y: i32, w: i32, h: i32) -> Result<HWND> {
    let cls = to_wide_null("BUTTON");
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
    fn default_providers_count_and_nvidia_default() {
        let providers = default_providers();
        assert_eq!(providers.len(), 7);
        assert_eq!(providers[0].id, "nvidia");
        assert!(providers[0].is_default);
        let state = OnboardingState::default();
        assert_eq!(state.selected_provider, "nvidia");
    }

    #[test]
    fn onboarding_step_gates_enforce_provider_and_disclosure() {
        let mut state = OnboardingState::default();
        assert_eq!(state.step, OnboardingStep::FirstLook);
        assert!(state.advance());
        assert_eq!(state.step, OnboardingStep::CliAgents);
        assert!(state.advance());
        assert_eq!(state.step, OnboardingStep::Providers);

        // Cannot advance past Providers with NVIDIA selected and no key configured.
        assert!(!state.can_advance());
        assert!(!state.advance());

        // Switching to local Ollama satisfies the provider gate.
        state.selected_provider = "ollama".to_string();
        assert!(state.advance());
        assert_eq!(state.step, OnboardingStep::DisclosurePrivacy);

        // Cannot advance until disclosure is accepted.
        assert!(!state.can_advance());
        assert!(!state.advance());
        state.disclosure_accepted = true;
        assert!(state.advance());
        assert_eq!(state.step, OnboardingStep::PermissionsVoiceStartup);

        // Final advance completes onboarding.
        assert!(state.advance());
        assert!(state.completed);
    }
}
