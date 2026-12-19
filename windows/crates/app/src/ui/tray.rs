//! System tray icon (`Shell_NotifyIconW`) with tooltip, left-click toggle, and right-click menu.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_SELECT, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON, IDI_APPLICATION,
    LoadIconW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SetForegroundWindow,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_CONTEXTMENU,
    WM_LBUTTONUP, WM_RBUTTONUP,
};
use windows::core::{PCWSTR, Result};

use super::{
    APP_NAME, AppMode, UiCommand, WM_MAGIX_TRAY, copy_wide_into, load_magix_icon, to_wide_null,
};

/// Stable tray icon identifier.
pub const TRAY_ICON_ID: u32 = 1;

/// Context menu command IDs.
pub mod menu_id {
    pub const OPEN_BOX: u32 = 1001;
    pub const MODE_DRY_RUN: u32 = 1010;
    pub const MODE_BACKGROUND: u32 = 1011;
    pub const MODE_DRIVE: u32 = 1012;
    pub const MODE_GUIDE: u32 = 1013;
    pub const SETTINGS: u32 = 1020;
    pub const HISTORY: u32 = 1021;
    pub const STOP: u32 = 1030;
    pub const QUIT: u32 = 1099;
}

/// Maps a context menu command ID to a `UiCommand`.
pub fn command_from_menu_id(id: u32) -> Option<UiCommand> {
    match id {
        menu_id::OPEN_BOX => Some(UiCommand::OpenCommandBox),
        menu_id::MODE_DRY_RUN => Some(UiCommand::SetMode(AppMode::DryRun)),
        menu_id::MODE_BACKGROUND => Some(UiCommand::SetMode(AppMode::Background)),
        menu_id::MODE_DRIVE => Some(UiCommand::SetMode(AppMode::Drive)),
        menu_id::MODE_GUIDE => Some(UiCommand::SetMode(AppMode::Guide)),
        menu_id::SETTINGS => Some(UiCommand::OpenSettings(None)),
        menu_id::HISTORY => Some(UiCommand::OpenHistory),
        menu_id::STOP => Some(UiCommand::StopTask),
        menu_id::QUIT => Some(UiCommand::Quit),
        _ => None,
    }
}

/// High-level action produced by handling `WM_MAGIX_TRAY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    None,
    LeftClickToggle,
    ShowMenu,
}

/// Decodes a `WM_MAGIX_TRAY` message's `lParam` into a `TrayEvent`.
pub fn decode_tray_message(lparam: LPARAM) -> TrayEvent {
    let msg = (lparam.0 & 0xFFFF) as u32;
    match msg {
        WM_LBUTTONUP | NIN_SELECT => TrayEvent::LeftClickToggle,
        WM_RBUTTONUP | WM_CONTEXTMENU => TrayEvent::ShowMenu,
        _ => TrayEvent::None,
    }
}

/// Owns the registered `Shell_NotifyIconW` tray icon and removes it on `Drop`.
pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
    custom_icon: Option<HICON>,
}

impl TrayIcon {
    /// Installs the Magix tray icon bound to `hwnd` using `WM_MAGIX_TRAY`.
    pub fn add(hwnd: HWND, tooltip: &str) -> Result<Self> {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_MAGIX_TRAY,
            ..Default::default()
        };

        let custom_icon = load_magix_icon(32);
        if let Some(icon) = custom_icon {
            data.hIcon = icon;
        } else if let Ok(icon) = unsafe { LoadIconW(None, IDI_APPLICATION) } {
            data.hIcon = icon;
        }
        copy_wide_into(&mut data.szTip, tooltip);

        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
        if !ok.as_bool() {
            if let Some(icon) = custom_icon {
                let _ = unsafe { DestroyIcon(icon) };
            }
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self {
            hwnd,
            added: true,
            custom_icon,
        })
    }

    /// Updates the tooltip text shown when hovering over the tray icon.
    pub fn set_tooltip(&self, tooltip: &str) -> bool {
        if !self.added {
            return false;
        }
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_TIP,
            ..Default::default()
        };
        copy_wide_into(&mut data.szTip, tooltip);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
    }

    /// Shows the right-click context menu at the cursor and returns the selected `UiCommand`.
    pub fn show_context_menu(&self, current_mode: AppMode) -> Option<UiCommand> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let append_str = |id: u32, label: &str, checked: bool| {
                let wide = to_wide_null(label);
                let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(wide.as_ptr()));
            };

            append_str(menu_id::OPEN_BOX, &format!("Open {APP_NAME} Box"), false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            append_str(
                menu_id::MODE_DRY_RUN,
                "Mode: Dry-run",
                current_mode == AppMode::DryRun,
            );
            append_str(
                menu_id::MODE_BACKGROUND,
                "Mode: Background",
                current_mode == AppMode::Background,
            );
            append_str(
                menu_id::MODE_DRIVE,
                "Mode: Drive",
                current_mode == AppMode::Drive,
            );
            append_str(
                menu_id::MODE_GUIDE,
                "Mode: Guide",
                current_mode == AppMode::Guide,
            );

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_str(menu_id::SETTINGS, "Settings…", false);
            append_str(menu_id::HISTORY, "History…", false);
            append_str(menu_id::STOP, "Stop Active Task", false);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            append_str(menu_id::QUIT, &format!("Quit {APP_NAME}"), false);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let selected = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            if selected.0 > 0 {
                command_from_menu_id(selected.0 as u32)
            } else {
                None
            }
        }
    }

    /// Removes the icon immediately (also called automatically on `Drop`).
    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
        self.added = false;
        if let Some(icon) = self.custom_icon.take() {
            let _ = unsafe { DestroyIcon(icon) };
        }
    }

    /// Helper for callers forwarding `WM_MAGIX_TRAY` directly.
    pub fn handle_message(&self, _wparam: WPARAM, lparam: LPARAM, mode: AppMode) -> Option<UiCommand> {
        match decode_tray_message(lparam) {
            TrayEvent::LeftClickToggle => Some(UiCommand::ToggleCommandBox),
            TrayEvent::ShowMenu => self.show_context_menu(mode),
            TrayEvent::None => None,
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_id_mapping_roundtrips() {
        assert_eq!(
            command_from_menu_id(menu_id::OPEN_BOX),
            Some(UiCommand::OpenCommandBox)
        );
        assert_eq!(
            command_from_menu_id(menu_id::MODE_DRY_RUN),
            Some(UiCommand::SetMode(AppMode::DryRun))
        );
        assert_eq!(
            command_from_menu_id(menu_id::MODE_DRIVE),
            Some(UiCommand::SetMode(AppMode::Drive))
        );
        assert_eq!(command_from_menu_id(menu_id::STOP), Some(UiCommand::StopTask));
        assert_eq!(command_from_menu_id(menu_id::QUIT), Some(UiCommand::Quit));
        assert_eq!(command_from_menu_id(9999), None);
    }

    #[test]
    fn decode_tray_events() {
        assert_eq!(
            decode_tray_message(LPARAM(WM_LBUTTONUP as isize)),
            TrayEvent::LeftClickToggle
        );
        assert_eq!(
            decode_tray_message(LPARAM(WM_RBUTTONUP as isize)),
            TrayEvent::ShowMenu
        );
        assert_eq!(decode_tray_message(LPARAM(0)), TrayEvent::None);
    }
}
