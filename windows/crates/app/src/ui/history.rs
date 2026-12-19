//! 6-clock History waterfall (See, Send, Think, Act, App, Check), search filter,
//! and TSV copy formatter.

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, HMENU, SW_SHOW, ShowWindow, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, Result};

use super::{APP_NAME, AppMode, CLASS_HISTORY, to_wide_null};

/// The 6 timing clocks shown in Magix's waterfall breakdown (milliseconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SixClocksMs {
    pub see_ms: u64,
    pub send_ms: u64,
    pub think_ms: u64,
    pub act_ms: u64,
    pub app_ms: u64,
    pub check_ms: u64,
}

impl SixClocksMs {
    pub fn total_ms(self) -> u64 {
        self.see_ms + self.send_ms + self.think_ms + self.act_ms + self.app_ms + self.check_ms
    }
}

/// Single task history entry with its 6-clock waterfall timing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub prompt: String,
    pub app_name: String,
    pub mode: AppMode,
    pub outcome: String,
    pub clocks: SixClocksMs,
}

/// Searchable history store with TSV formatting for clipboard copy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
    pub search_query: String,
}

impl HistoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.entries.push(entry);
    }

    /// Returns entries matching `search_query` case-insensitively across prompt, app, outcome, and mode.
    pub fn filtered(&self) -> Vec<&HistoryEntry> {
        let q = self.search_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|e| {
                e.prompt.to_ascii_lowercase().contains(&q)
                    || e.app_name.to_ascii_lowercase().contains(&q)
                    || e.outcome.to_ascii_lowercase().contains(&q)
                    || e.mode.display_name().to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    /// Formats the currently filtered entries as tab-separated values with the 6-clock columns.
    pub fn format_filtered_tsv(&self) -> String {
        format_tsv(&self.filtered())
    }
}

/// Formats history entries as TSV (`timestamp\tmode\tapp\tprompt\toutcome\tsee_ms\tsend_ms\tthink_ms\tact_ms\tapp_ms\tcheck_ms\ttotal_ms`).
pub fn format_tsv(entries: &[&HistoryEntry]) -> String {
    let mut out = String::from(
        "timestamp\tmode\tapp\tprompt\toutcome\tsee_ms\tsend_ms\tthink_ms\tact_ms\tapp_ms\tcheck_ms\ttotal_ms\n",
    );
    for e in entries {
        let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            clean(&e.timestamp),
            e.mode.as_str(),
            clean(&e.app_name),
            clean(&e.prompt),
            clean(&e.outcome),
            e.clocks.see_ms,
            e.clocks.send_ms,
            e.clocks.think_ms,
            e.clocks.act_ms,
            e.clocks.app_ms,
            e.clocks.check_ms,
            e.clocks.total_ms(),
        ));
    }
    out
}

/// Child control IDs for the History Win32 window.
pub mod ctrl_id {
    pub const SEARCH_EDIT: i32 = 5001;
    pub const COPY_TSV_BTN: i32 = 5002;
    pub const WATERFALL_LIST: i32 = 5010;
}

/// Minimal Win32 window host for the History waterfall viewer.
pub struct HistoryWindow {
    pub hwnd: HWND,
    pub search_edit: HWND,
}

impl HistoryWindow {
    pub fn create(store: &HistoryStore) -> Result<Self> {
        let class = to_wide_null(CLASS_HISTORY);
        let title = to_wide_null(&format!("{APP_NAME} History"));
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                240,
                160,
                760,
                480,
                None,
                None,
                None,
                None,
            )?
        };
        super::apply_hud_window_chrome(hwnd);

        let edit_cls = to_wide_null("EDIT");
        let query = to_wide_null(&store.search_query);
        let search_edit = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(edit_cls.as_ptr()),
                PCWSTR(query.as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                16,
                16,
                560,
                28,
                Some(hwnd),
                Some(HMENU(ctrl_id::SEARCH_EDIT as *mut _)),
                None,
                None,
            )?
        };

        create_control(hwnd, "BUTTON", "Copy TSV", ctrl_id::COPY_TSV_BTN, 588, 16, 140, 28)?;

        let summary = if store.entries.is_empty() {
            "No history entries recorded yet.".to_string()
        } else {
            store
                .filtered()
                .iter()
                .take(16)
                .map(|e| {
                    format!(
                        "{} [{}] {} — See:{} Send:{} Think:{} Act:{} App:{} Check:{} ms ({} ms)",
                        e.timestamp,
                        e.mode.display_name(),
                        e.prompt,
                        e.clocks.see_ms,
                        e.clocks.send_ms,
                        e.clocks.think_ms,
                        e.clocks.act_ms,
                        e.clocks.app_ms,
                        e.clocks.check_ms,
                        e.clocks.total_ms(),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        create_control(hwnd, "STATIC", &summary, ctrl_id::WATERFALL_LIST, 16, 56, 712, 370)?;

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        Ok(Self { hwnd, search_edit })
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

    fn sample_entries() -> HistoryStore {
        let mut store = HistoryStore::new();
        store.push(HistoryEntry {
            id: "1".to_string(),
            timestamp: "2026-12-19T10:00:00Z".to_string(),
            prompt: "Draft\treply".to_string(),
            app_name: "Outlook".to_string(),
            mode: AppMode::Guide,
            outcome: "done".to_string(),
            clocks: SixClocksMs {
                see_ms: 40,
                send_ms: 15,
                think_ms: 320,
                act_ms: 25,
                app_ms: 10,
                check_ms: 20,
            },
        });
        store.push(HistoryEntry {
            id: "2".to_string(),
            timestamp: "2026-12-19T10:05:00Z".to_string(),
            prompt: "Inspect build error".to_string(),
            app_name: "Windows Terminal".to_string(),
            mode: AppMode::DryRun,
            outcome: "answered".to_string(),
            clocks: SixClocksMs {
                see_ms: 35,
                send_ms: 12,
                think_ms: 210,
                act_ms: 0,
                app_ms: 0,
                check_ms: 5,
            },
        });
        store
    }

    #[test]
    fn history_filters_and_formats_tsv() {
        let mut store = sample_entries();
        assert_eq!(store.filtered().len(), 2);

        store.search_query = "outlook".to_string();
        assert_eq!(store.filtered().len(), 1);
        let tsv = store.format_filtered_tsv();
        assert!(tsv.starts_with(
            "timestamp\tmode\tapp\tprompt\toutcome\tsee_ms\tsend_ms\tthink_ms\tact_ms\tapp_ms\tcheck_ms\ttotal_ms\n"
        ));
        assert!(tsv.contains("Draft reply"));
        assert!(tsv.contains("\t40\t15\t320\t25\t10\t20\t430\n"));
    }
}
