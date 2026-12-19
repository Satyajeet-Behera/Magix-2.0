//! Floating Command Box Win32 window state & layout.
//!
//! Includes: status badge, disclosure banner, ask Edit box + Send, Mic/Live buttons,
//! 4-mode switch (Dry-run / Background / Drive / Guide with consent check),
//! Answer Card, active task timeline + Stop, and recent tasks.

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, HMENU, SW_HIDE, SW_SHOW, ShowWindow, WS_BORDER, WS_CHILD,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, Result};

use super::{APP_NAME, AppMode, AppUiState, CLASS_COMMAND_BOX, UiCommand, to_wide_null};

/// Answer Card shown inside the Command Box after a quick question or completion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerCard {
    pub title: String,
    pub body: String,
    pub source: Option<String>,
}

/// Child control IDs for the Command Box Win32 window.
pub mod ctrl_id {
    pub const STATUS_BADGE: i32 = 2001;
    pub const DISCLOSURE_BANNER: i32 = 2002;
    pub const ASK_EDIT: i32 = 2010;
    pub const SEND_BTN: i32 = 2011;
    pub const MIC_BTN: i32 = 2012;
    pub const LIVE_BTN: i32 = 2013;
    pub const MODE_DRY_RUN: i32 = 2020;
    pub const MODE_BACKGROUND: i32 = 2021;
    pub const MODE_DRIVE: i32 = 2022;
    pub const MODE_GUIDE: i32 = 2023;
    pub const ANSWER_CARD: i32 = 2030;
    pub const TIMELINE_LIST: i32 = 2040;
    pub const STOP_BTN: i32 = 2041;
    pub const RECENT_LIST: i32 = 2050;
}

/// Fixed pixel layout metrics for the floating Command Box (DPI-scalable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandBoxLayout {
    pub width: i32,
    pub height: i32,
    pub padding: i32,
    pub header_h: i32,
    pub disclosure_h: i32,
    pub ask_row_h: i32,
    pub mode_row_h: i32,
    pub answer_h: i32,
    pub timeline_h: i32,
    pub recent_h: i32,
}

impl Default for CommandBoxLayout {
    fn default() -> Self {
        Self {
            width: 540,
            height: 460,
            padding: 14,
            header_h: 28,
            disclosure_h: 34,
            ask_row_h: 36,
            mode_row_h: 32,
            answer_h: 82,
            timeline_h: 96,
            recent_h: 92,
        }
    }
}

/// Handles a `WM_COMMAND` control ID inside the Command Box.
pub fn handle_command(state: &mut AppUiState, id: i32, ask_text: &str) -> Option<UiCommand> {
    match id {
        ctrl_id::SEND_BTN => {
            let trimmed = ask_text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(UiCommand::SubmitPrompt {
                    text: trimmed.to_string(),
                    mode: state.mode,
                })
            }
        }
        ctrl_id::MIC_BTN => {
            state.mic_active = !state.mic_active;
            Some(UiCommand::ToggleMic)
        }
        ctrl_id::LIVE_BTN => {
            state.live_active = !state.live_active;
            Some(UiCommand::ToggleLive)
        }
        ctrl_id::MODE_DRY_RUN => {
            state.request_mode(AppMode::DryRun);
            Some(UiCommand::SetMode(AppMode::DryRun))
        }
        ctrl_id::MODE_BACKGROUND => {
            state.request_mode(AppMode::Background);
            Some(UiCommand::SetMode(AppMode::Background))
        }
        ctrl_id::MODE_DRIVE => {
            if state.request_mode(AppMode::Drive) {
                Some(UiCommand::SetMode(AppMode::Drive))
            } else {
                // Trigger confirmation pill instead of silently enabling Drive mode.
                state.confirm_pill.show(
                    "consent-drive",
                    "Allow Magix Drive mode to control your mouse and keyboard?",
                    std::time::Instant::now(),
                );
                None
            }
        }
        ctrl_id::MODE_GUIDE => {
            state.request_mode(AppMode::Guide);
            Some(UiCommand::SetMode(AppMode::Guide))
        }
        ctrl_id::STOP_BTN => Some(UiCommand::StopTask),
        _ => None,
    }
}

/// Win32 handle wrapper for the floating Command Box.
pub struct CommandBoxWindow {
    pub hwnd: HWND,
    pub ask_edit: HWND,
    pub layout: CommandBoxLayout,
}

impl CommandBoxWindow {
    pub fn create(x: i32, y: i32, state: &AppUiState) -> Result<Self> {
        let layout = CommandBoxLayout::default();
        let class = to_wide_null(CLASS_COMMAND_BOX);
        let title = to_wide_null(APP_NAME);

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP | WS_BORDER,
                x,
                y,
                layout.width,
                layout.height,
                None,
                None,
                None,
                None,
            )?
        };
        super::apply_hud_window_chrome(hwnd);

        let p = layout.padding;
        let inner_w = layout.width - p * 2;
        let mut cursor_y = p;

        // Status badge
        let badge_text = format!("{APP_NAME}  •  {}", state.badge.label());
        create_child(hwnd, "STATIC", &badge_text, ctrl_id::STATUS_BADGE, p, cursor_y, inner_w, layout.header_h)?;
        cursor_y += layout.header_h + 6;

        // Disclosure banner
        if state.disclosure_visible {
            create_child(
                hwnd,
                "STATIC",
                &state.disclosure_text,
                ctrl_id::DISCLOSURE_BANNER,
                p,
                cursor_y,
                inner_w,
                layout.disclosure_h,
            )?;
            cursor_y += layout.disclosure_h + 8;
        }

        // Ask Edit + Send + Mic + Live row
        let btn_w = 56;
        let edit_w = inner_w - (btn_w * 3) - 18;
        let edit_class = to_wide_null("EDIT");
        let empty = to_wide_null("");
        let ask_edit = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(edit_class.as_ptr()),
                PCWSTR(empty.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                p,
                cursor_y,
                edit_w,
                layout.ask_row_h,
                Some(hwnd),
                Some(HMENU(ctrl_id::ASK_EDIT as *mut _)),
                None,
                None,
            )?
        };
        let mut bx = p + edit_w + 6;
        create_child(hwnd, "BUTTON", "Send", ctrl_id::SEND_BTN, bx, cursor_y, btn_w, layout.ask_row_h)?;
        bx += btn_w + 6;
        create_child(hwnd, "BUTTON", "Mic", ctrl_id::MIC_BTN, bx, cursor_y, btn_w, layout.ask_row_h)?;
        bx += btn_w + 6;
        create_child(hwnd, "BUTTON", "Live", ctrl_id::LIVE_BTN, bx, cursor_y, btn_w, layout.ask_row_h)?;
        cursor_y += layout.ask_row_h + 8;

        // 4-mode switch row
        let mode_w = (inner_w - 18) / 4;
        for (idx, mode) in AppMode::ALL.iter().enumerate() {
            let id = match mode {
                AppMode::DryRun => ctrl_id::MODE_DRY_RUN,
                AppMode::Background => ctrl_id::MODE_BACKGROUND,
                AppMode::Drive => ctrl_id::MODE_DRIVE,
                AppMode::Guide => ctrl_id::MODE_GUIDE,
            };
            let label = if *mode == state.mode {
                format!("● {}", mode.display_name())
            } else {
                mode.display_name().to_string()
            };
            create_child(
                hwnd,
                "BUTTON",
                &label,
                id,
                p + (idx as i32) * (mode_w + 6),
                cursor_y,
                mode_w,
                layout.mode_row_h,
            )?;
        }
        cursor_y += layout.mode_row_h + 10;

        // Answer Card
        let answer_text = state
            .answer_card
            .as_ref()
            .map(|c| format!("{}\n{}", c.title, c.body))
            .unwrap_or_else(|| "Ask Magix to explain, draft, or act on your screen.".to_string());
        create_child(hwnd, "STATIC", &answer_text, ctrl_id::ANSWER_CARD, p, cursor_y, inner_w, layout.answer_h)?;
        cursor_y += layout.answer_h + 8;

        // Active task timeline + Stop button
        create_child(
            hwnd,
            "STATIC",
            "No active task.",
            ctrl_id::TIMELINE_LIST,
            p,
            cursor_y,
            inner_w - 78,
            layout.timeline_h,
        )?;
        create_child(
            hwnd,
            "BUTTON",
            "Stop",
            ctrl_id::STOP_BTN,
            p + inner_w - 70,
            cursor_y,
            70,
            32,
        )?;
        cursor_y += layout.timeline_h + 8;

        // Recent tasks
        create_child(
            hwnd,
            "STATIC",
            "Recent tasks will appear here.",
            ctrl_id::RECENT_LIST,
            p,
            cursor_y,
            inner_w,
            layout.recent_h,
        )?;

        Ok(Self {
            hwnd,
            ask_edit,
            layout,
        })
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

fn create_child(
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
    fn drive_mode_switch_triggers_consent_pill() {
        let mut state = AppUiState::new();
        assert!(!state.drive_consent_granted);
        let cmd = handle_command(&mut state, ctrl_id::MODE_DRIVE, "");
        assert_eq!(cmd, None);
        assert!(state.confirm_pill.visible);
        assert_eq!(state.mode, AppMode::DryRun);
    }

    #[test]
    fn send_ignores_blank_prompt() {
        let mut state = AppUiState::new();
        assert_eq!(handle_command(&mut state, ctrl_id::SEND_BTN, "   "), None);
        assert_eq!(
            handle_command(&mut state, ctrl_id::SEND_BTN, "Summarize this window"),
            Some(UiCommand::SubmitPrompt {
                text: "Summarize this window".to_string(),
                mode: AppMode::DryRun,
            })
        );
    }
}
