//! Native Win32 + Direct2D/DirectWrite GUI for Freefall (zero WebView/Electron).
//!
//! All modules keep pure state/layout/guard logic decoupled from Win32 window handles
//! so unit tests can exercise state machines, anti-spoof checks, TTL fades, and
//! formatters without needing a display session.

pub mod command_box;
pub mod history;
pub mod onboarding;
pub mod overlay;
pub mod settings;
pub mod tray;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

/// Branding kept as "Freefall" per UI parity requirement.
pub const APP_NAME: &str = "Freefall";

/// Custom Win32 message IDs posted to the message/coordinator window.
pub const WM_FREEFALL_TRAY: u32 = WM_APP + 101;
pub const WM_FREEFALL_COMMAND: u32 = WM_APP + 102;
pub const WM_FREEFALL_OVERLAY_TICK: u32 = WM_APP + 103;

/// Registered Win32 class names.
pub const CLASS_TRAY_MSG: &str = "FreefallTrayMsgWnd";
pub const CLASS_OVERLAY: &str = "FreefallOverlayWnd";
pub const CLASS_COMMAND_BOX: &str = "FreefallCommandBoxWnd";
pub const CLASS_ONBOARDING: &str = "FreefallOnboardingWnd";
pub const CLASS_SETTINGS: &str = "FreefallSettingsWnd";
pub const CLASS_HISTORY: &str = "FreefallHistoryWnd";

/// Freefall color palette (COLORREF is 0x00BBGGRR on Windows).
pub mod palette {
    use super::*;

    pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    pub const fn rgba_f(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub const BG_DARK: COLORREF = rgb(18, 20, 26);
    pub const BG_SURFACE: COLORREF = rgb(28, 31, 40);
    pub const BG_INPUT: COLORREF = rgb(36, 40, 52);
    pub const TEXT_PRIMARY: COLORREF = rgb(240, 243, 248);
    pub const TEXT_MUTED: COLORREF = rgb(154, 162, 178);
    pub const ACCENT_BLUE: COLORREF = rgb(64, 140, 255);
    pub const ACCENT_GREEN: COLORREF = rgb(46, 204, 113);
    pub const ACCENT_AMBER: COLORREF = rgb(245, 176, 65);
    pub const ACCENT_RED: COLORREF = rgb(231, 76, 60);
    pub const BORDER_SUBTLE: COLORREF = rgb(52, 58, 74);

    pub const D2D_TRANSPARENT: D2D1_COLOR_F = rgba_f(0, 0, 0, 0.0);
    pub const D2D_BLUE: D2D1_COLOR_F = rgba_f(64, 140, 255, 0.95);
    pub const D2D_GREEN: D2D1_COLOR_F = rgba_f(46, 204, 113, 0.95);
    pub const D2D_AMBER: D2D1_COLOR_F = rgba_f(245, 176, 65, 0.95);
    pub const D2D_RED: D2D1_COLOR_F = rgba_f(231, 76, 60, 0.95);
    pub const D2D_VIOLET: D2D1_COLOR_F = rgba_f(155, 114, 255, 0.95);
    pub const D2D_SLATE: D2D1_COLOR_F = rgba_f(148, 163, 184, 0.90);
    pub const D2D_SURFACE: D2D1_COLOR_F = rgba_f(22, 25, 34, 0.92);
    pub const D2D_WHITE: D2D1_COLOR_F = rgba_f(245, 247, 250, 0.98);
    pub const D2D_MUTED: D2D1_COLOR_F = rgba_f(175, 184, 198, 0.92);
}

/// Execution mode selected in the tray menu or Command Box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AppMode {
    #[default]
    DryRun,
    Background,
    Drive,
    Guide,
}

impl AppMode {
    pub const ALL: [AppMode; 4] = [
        AppMode::DryRun,
        AppMode::Background,
        AppMode::Drive,
        AppMode::Guide,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            AppMode::DryRun => "Dry-run",
            AppMode::Background => "Background",
            AppMode::Drive => "Drive",
            AppMode::Guide => "Guide",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AppMode::DryRun => "dry-run",
            AppMode::Background => "background",
            AppMode::Drive => "drive",
            AppMode::Guide => "guide",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            AppMode::DryRun => "Plans and previews actions without touching your screen.",
            AppMode::Background => "Works in background apps without moving your cursor.",
            AppMode::Drive => "Controls mouse and keyboard directly (requires consent).",
            AppMode::Guide => "Draws visual pointers and steps so you stay in control.",
        }
    }

    /// Drive mode moves the user's real pointer/keyboard and requires explicit consent.
    pub fn requires_consent(self) -> bool {
        matches!(self, AppMode::Drive)
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "background" | "bg" => AppMode::Background,
            "drive" | "auto" => AppMode::Drive,
            "guide" | "show" => AppMode::Guide,
            _ => AppMode::DryRun,
        }
    }
}

/// Live connection/privacy status shown in the Command Box badge and tray tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ConnectionBadge {
    #[default]
    Ready,
    Connecting,
    Offline,
    /// Frames are held due to Secure Desktop, excluded app, or privacy pause.
    Held,
}

impl ConnectionBadge {
    pub fn label(self) -> &'static str {
        match self {
            ConnectionBadge::Ready => "Ready",
            ConnectionBadge::Connecting => "Connecting",
            ConnectionBadge::Offline => "Offline",
            ConnectionBadge::Held => "Frames Held",
        }
    }

    pub fn color(self) -> COLORREF {
        match self {
            ConnectionBadge::Ready => palette::ACCENT_GREEN,
            ConnectionBadge::Connecting => palette::ACCENT_AMBER,
            ConnectionBadge::Offline => palette::ACCENT_RED,
            ConnectionBadge::Held => palette::ACCENT_AMBER,
        }
    }
}

/// Single step in the active task timeline inside the Command Box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineStep {
    pub index: u32,
    pub label: String,
    pub done: bool,
    pub active: bool,
}

/// Currently running task displayed in the Command Box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveTaskInfo {
    pub task_id: String,
    pub prompt: String,
    pub mode: AppMode,
    pub status: String,
    pub steps: Vec<TimelineStep>,
}

/// Summary row for recent tasks in the Command Box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentTask {
    pub task_id: String,
    pub prompt: String,
    pub mode: AppMode,
    pub outcome: String,
    pub timestamp: String,
}

/// Actions emitted by any UI surface for `main.rs` to dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiCommand {
    ToggleCommandBox,
    OpenCommandBox,
    HideCommandBox,
    SetMode(AppMode),
    ConsentGranted(AppMode),
    SubmitPrompt { text: String, mode: AppMode },
    ToggleMic,
    ToggleLive,
    StopTask,
    ConfirmDecision { id: String, approved: bool },
    OpenSettings(Option<settings::SettingsPane>),
    OpenHistory,
    OpenOnboarding,
    CompleteOnboarding,
    SaveApiKey { provider: String, key: String },
    TestProvider { provider: String },
    UpdateExcludedApps(Vec<String>),
    SetStartAtLogin(bool),
    CopyDiagnosticReport,
    CopyHistoryTsv(String),
    Quit,
}

/// Shared UI state consumed by the tray, overlay, command box, onboarding, settings, and history.
#[derive(Debug, Clone)]
pub struct AppUiState {
    pub badge: ConnectionBadge,
    pub mode: AppMode,
    pub drive_consent_granted: bool,
    pub disclosure_visible: bool,
    pub disclosure_text: String,
    pub drop_state: overlay::DropState,
    pub confirm_pill: overlay::ConfirmPillState,
    pub draw_queue: overlay::DrawQueue,
    pub answer_card: Option<command_box::AnswerCard>,
    pub active_task: Option<ActiveTaskInfo>,
    pub recent_tasks: Vec<RecentTask>,
    pub mic_active: bool,
    pub live_active: bool,
    pub command_box_visible: bool,
    pub onboarding: onboarding::OnboardingState,
    pub settings: settings::SettingsState,
    pub history: history::HistoryStore,
    pending_commands: Vec<UiCommand>,
}

impl Default for AppUiState {
    fn default() -> Self {
        Self {
            badge: ConnectionBadge::Ready,
            mode: AppMode::DryRun,
            drive_consent_granted: false,
            disclosure_visible: true,
            disclosure_text: "Screen frames stay local unless sent to your chosen model provider."
                .to_string(),
            drop_state: overlay::DropState::Idle,
            confirm_pill: overlay::ConfirmPillState::default(),
            draw_queue: overlay::DrawQueue::default(),
            answer_card: None,
            active_task: None,
            recent_tasks: Vec::new(),
            mic_active: false,
            live_active: false,
            command_box_visible: false,
            onboarding: onboarding::OnboardingState::default(),
            settings: settings::SettingsState::default(),
            history: history::HistoryStore::default(),
            pending_commands: Vec::new(),
        }
    }
}

impl AppUiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_command(&mut self, cmd: UiCommand) {
        self.pending_commands.push(cmd);
    }

    pub fn drain_commands(&mut self) -> Vec<UiCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    /// Requests a mode change, enforcing explicit consent for `AppMode::Drive`.
    /// Returns `true` if the mode changed immediately, or `false` if consent is required.
    pub fn request_mode(&mut self, mode: AppMode) -> bool {
        if mode.requires_consent() && !self.drive_consent_granted {
            return false;
        }
        self.mode = mode;
        self.push_command(UiCommand::SetMode(mode));
        true
    }

    /// Records explicit user consent for Drive mode and switches to it.
    pub fn grant_drive_consent(&mut self) {
        self.drive_consent_granted = true;
        self.mode = AppMode::Drive;
        self.push_command(UiCommand::ConsentGranted(AppMode::Drive));
        self.push_command(UiCommand::SetMode(AppMode::Drive));
    }

    pub fn tray_tooltip(&self) -> String {
        format!(
            "{} — {} ({})",
            APP_NAME,
            self.badge.label(),
            self.mode.display_name()
        )
    }
}

/// Converts a UTF-8 string into a NUL-terminated UTF-16 buffer for Win32 APIs.
pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copies a UTF-8 string into a fixed-size UTF-16 array, truncating safely with a NUL terminator.
pub fn copy_wide_into(dst: &mut [u16], s: &str) {
    if dst.is_empty() {
        return;
    }
    dst.fill(0);
    let max_units = dst.len() - 1;
    for (slot, unit) in dst.iter_mut().zip(s.encode_utf16().take(max_units)) {
        *slot = unit;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_drive_requires_consent() {
        let mut state = AppUiState::new();
        assert_eq!(state.mode, AppMode::DryRun);
        assert!(!state.request_mode(AppMode::Drive));
        assert_eq!(state.mode, AppMode::DryRun);

        assert!(state.request_mode(AppMode::Guide));
        assert_eq!(state.mode, AppMode::Guide);

        state.grant_drive_consent();
        assert_eq!(state.mode, AppMode::Drive);
        assert!(state.drive_consent_granted);
    }

    #[test]
    fn copy_wide_into_truncates_safely() {
        let mut buf = [0u16; 6];
        copy_wide_into(&mut buf, "Freefall");
        assert_eq!(buf[5], 0);
        let decoded = String::from_utf16_lossy(&buf[..5]);
        assert_eq!(decoded, "Freef");
    }
}
