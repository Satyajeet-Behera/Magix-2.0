//! Native Win32 + Direct2D/DirectWrite GUI for Magix (zero WebView/Electron).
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
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SendMessageW, WM_APP,
    WM_SETICON,
};

/// Embedded Magix multi-resolution `.ico` bytes (16..256px RGBA).
pub const MAGIX_ICO_BYTES: &[u8] =
    include_bytes!("../../../../../assets/brand/windows/magix.ico");

/// Embedded Magix 512x128 HUD header banner PNG bytes.
pub const MAGIX_HEADER_PNG: &[u8] =
    include_bytes!("../../../../../assets/brand/windows/magix_header.png");

/// Embedded Magix 256x256 splash PNG bytes.
pub const MAGIX_SPLASH_PNG: &[u8] =
    include_bytes!("../../../../../assets/brand/windows/magix_splash_256.png");

/// User-facing application brand name.
pub const APP_NAME: &str = "Magix";

/// Custom Win32 message IDs posted to the message/coordinator window.
pub const WM_MAGIX_TRAY: u32 = WM_APP + 101;
pub const WM_MAGIX_COMMAND: u32 = WM_APP + 102;
pub const WM_MAGIX_OVERLAY_TICK: u32 = WM_APP + 103;

/// Registered Win32 class names.
pub const CLASS_TRAY_MSG: &str = "MagixTrayMsgWnd";
pub const CLASS_OVERLAY: &str = "MagixOverlayWnd";
pub const CLASS_COMMAND_BOX: &str = "MagixCommandBoxWnd";
pub const CLASS_ONBOARDING: &str = "MagixOnboardingWnd";
pub const CLASS_SETTINGS: &str = "MagixSettingsWnd";
pub const CLASS_HISTORY: &str = "MagixHistoryWnd";

/// Magix J.A.R.V.I.S.-inspired HUD color palette (COLORREF is 0x00BBGGRR on Windows).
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

    /// Deep obsidian/navy background (`#060B18`).
    pub const BG_DARK: COLORREF = rgb(6, 11, 24);
    /// Dark navy HUD surface (`#0A1328`).
    pub const BG_SURFACE: COLORREF = rgb(10, 19, 40);
    /// Elevated navy input surface (`#111E3A`).
    pub const BG_INPUT: COLORREF = rgb(17, 30, 58);
    /// Crisp HUD ice-white primary text (`#E6F4FF`).
    pub const TEXT_PRIMARY: COLORREF = rgb(230, 244, 255);
    /// Muted steel-blue secondary text (`#8CB4D9`).
    pub const TEXT_MUTED: COLORREF = rgb(140, 180, 217);
    /// Electric cyan HUD accent (`#00E5FF`).
    pub const ACCENT_CYAN: COLORREF = rgb(0, 229, 255);
    /// Cobalt blue HUD accent (`#1E88E5`).
    pub const ACCENT_BLUE: COLORREF = rgb(30, 136, 229);
    pub const ACCENT_GREEN: COLORREF = rgb(46, 204, 113);
    pub const ACCENT_AMBER: COLORREF = rgb(245, 176, 65);
    pub const ACCENT_RED: COLORREF = rgb(231, 76, 60);
    /// Subtle HUD cyan-tinted border (`#163B66`).
    pub const BORDER_SUBTLE: COLORREF = rgb(22, 59, 102);

    pub const D2D_TRANSPARENT: D2D1_COLOR_F = rgba_f(0, 0, 0, 0.0);
    /// Electric cyan (`#00E5FF`) for active HUD arcs and borders.
    pub const D2D_CYAN: D2D1_COLOR_F = rgba_f(0, 229, 255, 0.96);
    /// Soft electric cyan glow (`#00E5FF` at 35% alpha).
    pub const D2D_CYAN_GLOW: D2D1_COLOR_F = rgba_f(0, 229, 255, 0.35);
    /// Cobalt blue (`#1E88E5`) for secondary HUD rings and actions.
    pub const D2D_BLUE: D2D1_COLOR_F = rgba_f(30, 136, 229, 0.95);
    pub const D2D_GREEN: D2D1_COLOR_F = rgba_f(46, 204, 113, 0.95);
    pub const D2D_AMBER: D2D1_COLOR_F = rgba_f(245, 176, 65, 0.95);
    pub const D2D_RED: D2D1_COLOR_F = rgba_f(231, 76, 60, 0.95);
    pub const D2D_VIOLET: D2D1_COLOR_F = rgba_f(124, 140, 255, 0.95);
    pub const D2D_SLATE: D2D1_COLOR_F = rgba_f(140, 180, 217, 0.85);
    /// Deep obsidian/navy translucent HUD surface (`#060B18`).
    pub const D2D_SURFACE: D2D1_COLOR_F = rgba_f(6, 11, 24, 0.94);
    pub const D2D_WHITE: D2D1_COLOR_F = rgba_f(230, 244, 255, 0.98);
    pub const D2D_MUTED: D2D1_COLOR_F = rgba_f(140, 180, 217, 0.92);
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

/// Selects the best-matching icon frame slice from a `.ico` file for `desired_size` px.
pub fn select_ico_frame(ico_bytes: &[u8], desired_size: u16) -> Option<&[u8]> {
    if ico_bytes.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico_bytes[0], ico_bytes[1]]);
    let ico_type = u16::from_le_bytes([ico_bytes[2], ico_bytes[3]]);
    let count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 {
        return None;
    }
    let dir_end = 6usize.checked_add(count.checked_mul(16)?)?;
    if ico_bytes.len() < dir_end {
        return None;
    }

    let mut best: Option<(u32, &[u8])> = None;
    for idx in 0..count {
        let off = 6 + idx * 16;
        let w = match ico_bytes[off] {
            0 => 256u16,
            n => n as u16,
        };
        let bytes_in_res = u32::from_le_bytes([
            ico_bytes[off + 8],
            ico_bytes[off + 9],
            ico_bytes[off + 10],
            ico_bytes[off + 11],
        ]) as usize;
        let img_offset = u32::from_le_bytes([
            ico_bytes[off + 12],
            ico_bytes[off + 13],
            ico_bytes[off + 14],
            ico_bytes[off + 15],
        ]) as usize;
        let img_end = img_offset.checked_add(bytes_in_res)?;
        if img_end > ico_bytes.len() || bytes_in_res == 0 {
            continue;
        }
        let diff = w.abs_diff(desired_size) as u32;
        if best.is_none_or(|(best_diff, _)| diff < best_diff) {
            best = Some((diff, &ico_bytes[img_offset..img_end]));
        }
    }
    best.map(|(_, slice)| slice)
}

/// Creates a native `HICON` from the embedded `MAGIX_ICO_BYTES` without needing `windres.exe`.
pub fn load_magix_icon(desired_size: u16) -> Option<HICON> {
    let frame = select_ico_frame(MAGIX_ICO_BYTES, desired_size)?;
    unsafe {
        CreateIconFromResourceEx(
            frame,
            true,
            0x0003_0000,
            desired_size as i32,
            desired_size as i32,
            LR_DEFAULTCOLOR,
        )
        .ok()
    }
}

fn cached_window_icon(slot: &std::sync::OnceLock<usize>, desired_size: u16) -> Option<HICON> {
    let raw = *slot.get_or_init(|| load_magix_icon(desired_size).map_or(0, |h| h.0 as usize));
    (raw != 0).then_some(HICON(raw as *mut std::ffi::c_void))
}

/// Applies the Magix J.A.R.V.I.S. HUD dark navy titlebar, cyan border, and window icon.
pub fn apply_hud_window_chrome(hwnd: HWND) {
    static SMALL_ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    static BIG_ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let caption_color = palette::BG_DARK.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let border_color = palette::ACCENT_CYAN.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        if let Some(small) = cached_window_icon(&SMALL_ICON, 16) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small.0 as isize)),
            );
        }
        if let Some(big) = cached_window_icon(&BIG_ICON, 32) {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big.0 as isize)),
            );
        }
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
        copy_wide_into(&mut buf, "MagixHUD");
        assert_eq!(buf[5], 0);
        let decoded = String::from_utf16_lossy(&buf[..5]);
        assert_eq!(decoded, "Magix");
    }

    #[test]
    fn embedded_magix_ico_and_brand_assets_parse_cleanly() {
        assert!(!MAGIX_HEADER_PNG.is_empty());
        assert!(!MAGIX_SPLASH_PNG.is_empty());
        assert!(select_ico_frame(MAGIX_ICO_BYTES, 16).is_some());
        assert!(select_ico_frame(MAGIX_ICO_BYTES, 32).is_some());
        assert!(select_ico_frame(MAGIX_ICO_BYTES, 256).is_some());
    }
}
