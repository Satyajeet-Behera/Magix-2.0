//! Transparent always-on-top overlay window (`WS_EX_LAYERED | WS_EX_TOPMOST |
//! WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`) excluded from screen capture via
//! `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`.
//!
//! Renders:
//! - Companion Drop (7 states: Idle, Listening, Thinking, Working, Waiting, Done, Error)
//! - Anti-spoof ConfirmPill (0.5s settle duration + rejects `GetMessageExtraInfo() == 0x05C7D1FE`)
//! - TTL-fading draw shapes (`box`, `circle`, `arrow`, `step`, `label`, `card`, `pen`,
//!   `marker`, `erase`, `clear`, `answer`).

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows_numerics::Vector2;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1Factory,
    ID2D1HwndRenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWriteCreateFactory,
    IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetMessageExtraInfo, GetSystemMetrics, LWA_COLORKEY, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOWNOACTIVATE,
    SetLayeredWindowAttributes, SetWindowDisplayAffinity, ShowWindow, WDA_EXCLUDEFROMCAPTURE,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};

use super::{CLASS_OVERLAY, palette, to_wide_null};

/// Synthetic input tag written into `dwExtraInfo` by Magix's own injector.
/// The ConfirmPill guard refuses clicks carrying this tag to prevent self-approval.
pub const AGENT_INPUT_TAG: isize = 0x05C7_D1FE;

/// Minimum settle duration before ConfirmPill buttons accept real user clicks.
pub const CONFIRM_SETTLE_DURATION: Duration = Duration::from_millis(500);

/// Companion Drop visual state (7 HUD states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DropState {
    #[default]
    Idle,
    Listening,
    Thinking,
    Working,
    Waiting,
    Done,
    Error,
}

impl DropState {
    pub const ALL: [DropState; 7] = [
        DropState::Idle,
        DropState::Listening,
        DropState::Thinking,
        DropState::Working,
        DropState::Waiting,
        DropState::Done,
        DropState::Error,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DropState::Idle => "Idle",
            DropState::Listening => "Listening",
            DropState::Thinking => "Thinking",
            DropState::Working => "Working",
            DropState::Waiting => "Waiting",
            DropState::Done => "Done",
            DropState::Error => "Error",
        }
    }

    pub fn color(self) -> D2D1_COLOR_F {
        match self {
            DropState::Idle => palette::D2D_SLATE,
            DropState::Listening => palette::D2D_CYAN,
            DropState::Thinking => palette::D2D_VIOLET,
            DropState::Working => palette::D2D_BLUE,
            DropState::Waiting => palette::D2D_AMBER,
            DropState::Done => palette::D2D_GREEN,
            DropState::Error => palette::D2D_RED,
        }
    }
}

/// Reason a ConfirmPill decision was blocked by the anti-spoof guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmRejectReason {
    /// Pill is not currently shown.
    NotVisible,
    /// Less than 500ms has elapsed since the pill appeared.
    Settling,
    /// Click carried Magix's synthetic `AGENT_INPUT_TAG`.
    SyntheticInput,
}

/// Anti-spoof confirmation pill shown before sensitive or Drive actions.
#[derive(Debug, Clone)]
pub struct ConfirmPillState {
    pub id: String,
    pub prompt: String,
    pub approve_label: String,
    pub deny_label: String,
    pub visible: bool,
    shown_at: Option<Instant>,
    pub settle_duration: Duration,
}

impl Default for ConfirmPillState {
    fn default() -> Self {
        Self {
            id: String::new(),
            prompt: String::new(),
            approve_label: "Allow".to_string(),
            deny_label: "Deny".to_string(),
            visible: false,
            shown_at: None,
            settle_duration: CONFIRM_SETTLE_DURATION,
        }
    }
}

impl ConfirmPillState {
    /// Displays the pill and resets the 0.5s settle clock.
    pub fn show(&mut self, id: impl Into<String>, prompt: impl Into<String>, now: Instant) {
        self.id = id.into();
        self.prompt = prompt.into();
        self.visible = true;
        self.shown_at = Some(now);
    }

    /// Dismisses the pill and clears its clock.
    pub fn dismiss(&mut self) {
        self.visible = false;
        self.shown_at = None;
        self.id.clear();
        self.prompt.clear();
    }

    /// Pure anti-spoof validation checking visibility, settle time, and `extra_info`.
    pub fn check_decision(
        &self,
        now: Instant,
        extra_info: isize,
    ) -> std::result::Result<(), ConfirmRejectReason> {
        if !self.visible {
            return Err(ConfirmRejectReason::NotVisible);
        }
        if extra_info == AGENT_INPUT_TAG {
            return Err(ConfirmRejectReason::SyntheticInput);
        }
        let Some(shown_at) = self.shown_at else {
            return Err(ConfirmRejectReason::Settling);
        };
        if now.saturating_duration_since(shown_at) < self.settle_duration {
            return Err(ConfirmRejectReason::Settling);
        }
        Ok(())
    }

    /// Convenience guard querying Win32 `GetMessageExtraInfo()`.
    pub fn check_live_click(&self) -> std::result::Result<(), ConfirmRejectReason> {
        let extra = unsafe { GetMessageExtraInfo() }.0;
        self.check_decision(Instant::now(), extra)
    }

    /// Remaining settle fraction in `[0.0, 1.0]` for rendering a subtle progress ring.
    pub fn settle_progress(&self, now: Instant) -> f32 {
        let Some(shown_at) = self.shown_at else {
            return 0.0;
        };
        if self.settle_duration.is_zero() {
            return 1.0;
        }
        let elapsed = now.saturating_duration_since(shown_at).as_secs_f32();
        (elapsed / self.settle_duration.as_secs_f32()).clamp(0.0, 1.0)
    }
}

/// Overlay draw primitive kinds matching the Freefall protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DrawShapeKind {
    Box { x: f32, y: f32, w: f32, h: f32 },
    Circle { cx: f32, cy: f32, radius: f32 },
    Arrow { x1: f32, y1: f32, x2: f32, y2: f32 },
    Step { x: f32, y: f32, number: u32, text: String },
    Label { x: f32, y: f32, text: String },
    Card { x: f32, y: f32, w: f32, h: f32, title: String, body: String },
    Pen { points: Vec<(f32, f32)> },
    Marker { points: Vec<(f32, f32)>, width: f32 },
    Erase { x: f32, y: f32, radius: f32 },
    Clear,
    Answer { x: f32, y: f32, w: f32, h: f32, text: String },
}

/// Single queued shape with creation timestamp, TTL, and fade window.
#[derive(Debug, Clone)]
pub struct DrawItem {
    pub id: String,
    pub kind: DrawShapeKind,
    pub color: D2D1_COLOR_F,
    pub created_at: Instant,
    pub ttl: Duration,
    pub fade_duration: Duration,
}

impl DrawItem {
    pub fn new(
        id: impl Into<String>,
        kind: DrawShapeKind,
        color: D2D1_COLOR_F,
        ttl: Duration,
        now: Instant,
    ) -> Self {
        let fade = Duration::from_millis(600).min(ttl / 2);
        Self {
            id: id.into(),
            kind,
            color,
            created_at: now,
            ttl,
            fade_duration: fade,
        }
    }

    /// Computes opacity in `[0.0, 1.0]` at timestamp `now`.
    pub fn alpha_at(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.created_at);
        if elapsed >= self.ttl {
            return 0.0;
        }
        let remaining = self.ttl - elapsed;
        if !self.fade_duration.is_zero() && remaining < self.fade_duration {
            (remaining.as_secs_f32() / self.fade_duration.as_secs_f32()).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.created_at) >= self.ttl
    }
}

/// Manages active overlay draw primitives with `erase`, `clear`, and TTL expiration.
#[derive(Debug, Clone, Default)]
pub struct DrawQueue {
    items: Vec<DrawItem>,
}

impl DrawQueue {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(&mut self, item: DrawItem) {
        match &item.kind {
            DrawShapeKind::Clear => {
                self.items.clear();
            }
            DrawShapeKind::Erase { x, y, radius } => {
                let (ex, ey, er) = (*x, *y, *radius);
                let r2 = er * er;
                self.items.retain(|existing| match &existing.kind {
                    DrawShapeKind::Box { x, y, w, h } => {
                        let cx = x + w * 0.5;
                        let cy = y + h * 0.5;
                        (cx - ex).powi(2) + (cy - ey).powi(2) > r2
                    }
                    DrawShapeKind::Circle { cx, cy, .. } => {
                        (cx - ex).powi(2) + (cy - ey).powi(2) > r2
                    }
                    DrawShapeKind::Step { x, y, .. } | DrawShapeKind::Label { x, y, .. } => {
                        (x - ex).powi(2) + (y - ey).powi(2) > r2
                    }
                    _ => true,
                });
            }
            _ => {
                self.items.push(item);
            }
        }
    }

    /// Removes all items whose TTL has elapsed.
    pub fn prune(&mut self, now: Instant) {
        self.items.retain(|item| !item.is_expired(now));
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn items(&self) -> &[DrawItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Virtual-screen bounds used to size the overlay window.
pub fn virtual_screen_rect() -> RECT {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

/// Creates the layered, click-through-ready, capture-excluded overlay HWND.
pub fn create_overlay_window(owner_or_null: Option<HWND>) -> Result<HWND> {
    let class = to_wide_null(CLASS_OVERLAY);
    let title = to_wide_null("Magix Overlay");
    let rect = virtual_screen_rect();
    let ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            rect.left,
            rect.top,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
            owner_or_null,
            None,
            None,
            None,
        )?
    };

    unsafe {
        // Pure black acts as the transparent color key so Direct2D shapes float cleanly.
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_COLORKEY);
        // Exclude Magix's own overlay from screenshots/WGC capture loops.
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    Ok(hwnd)
}

/// Direct2D + DirectWrite renderer bound to the overlay HWND.
pub struct OverlayRenderer {
    d2d_factory: ID2D1Factory,
    _dwrite_factory: IDWriteFactory,
    render_target: Option<ID2D1HwndRenderTarget>,
    text_format: IDWriteTextFormat,
    title_format: IDWriteTextFormat,
}

impl OverlayRenderer {
    pub fn new() -> Result<Self> {
        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let text_format = unsafe {
            dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_REGULAR,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.0,
                w!("en-US"),
            )?
        };
        let title_format = unsafe {
            dwrite_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.0,
                w!("en-US"),
            )?
        };

        Ok(Self {
            d2d_factory,
            _dwrite_factory: dwrite_factory,
            render_target: None,
            text_format,
            title_format,
        })
    }

    fn ensure_target(&mut self, hwnd: HWND, width: u32, height: u32) -> Result<&ID2D1HwndRenderTarget> {
        if self.render_target.is_none() {
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U {
                    width: width.max(1),
                    height: height.max(1),
                },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = unsafe { self.d2d_factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)? };
            self.render_target = Some(rt);
        }
        Ok(self.render_target.as_ref().expect("render target initialized"))
    }

    /// Renders the Companion Drop, active draw queue, and optional ConfirmPill.
    pub fn render(
        &mut self,
        hwnd: HWND,
        width: u32,
        height: u32,
        drop_state: DropState,
        queue: &DrawQueue,
        confirm_pill: &ConfirmPillState,
        now: Instant,
    ) -> Result<()> {
        let rt = self.ensure_target(hwnd, width, height)?.clone();
        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            }));

            // 1. Queued draw shapes with TTL fade.
            for item in queue.items() {
                let alpha = item.alpha_at(now);
                if alpha <= 0.01 {
                    continue;
                }
                let mut color = item.color;
                color.a *= alpha;
                if let Ok(brush) = rt.CreateSolidColorBrush(&color, None) {
                    match &item.kind {
                        DrawShapeKind::Box { x, y, w, h } => {
                            let rect = D2D_RECT_F {
                                left: *x,
                                top: *y,
                                right: x + w,
                                bottom: y + h,
                            };
                            rt.DrawRectangle(&rect, &brush, 2.5, None);
                        }
                        DrawShapeKind::Circle { cx, cy, radius } => {
                            let ellipse = D2D1_ELLIPSE {
                                point: Vector2 { X: *cx, Y: *cy },
                                radiusX: *radius,
                                radiusY: *radius,
                            };
                            rt.DrawEllipse(&ellipse, &brush, 2.5, None);
                        }
                        DrawShapeKind::Arrow { x1, y1, x2, y2 } => {
                            rt.DrawLine(
                                Vector2 { X: *x1, Y: *y1 },
                                Vector2 { X: *x2, Y: *y2 },
                                &brush,
                                2.5,
                                None,
                            );
                        }
                        DrawShapeKind::Step { x, y, number, text } => {
                            let ellipse = D2D1_ELLIPSE {
                                point: Vector2 { X: *x, Y: *y },
                                radiusX: 12.0,
                                radiusY: 12.0,
                            };
                            rt.FillEllipse(&ellipse, &brush);
                            if let Ok(white) = rt.CreateSolidColorBrush(&palette::D2D_WHITE, None) {
                                let label = format!("{number}  {text}");
                                let wide: Vec<u16> = label.encode_utf16().collect();
                                let rect = D2D_RECT_F {
                                    left: x - 6.0,
                                    top: y - 9.0,
                                    right: x + 280.0,
                                    bottom: y + 16.0,
                                };
                                rt.DrawText(
                                    &wide,
                                    &self.title_format,
                                    &rect,
                                    &white,
                                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                                    Default::default(),
                                );
                            }
                        }
                        DrawShapeKind::Label { x, y, text } => {
                            let wide: Vec<u16> = text.encode_utf16().collect();
                            let rect = D2D_RECT_F {
                                left: *x,
                                top: *y,
                                right: x + 360.0,
                                bottom: y + 32.0,
                            };
                            rt.DrawText(
                                &wide,
                                &self.text_format,
                                &rect,
                                &brush,
                                D2D1_DRAW_TEXT_OPTIONS_NONE,
                                Default::default(),
                            );
                        }
                        DrawShapeKind::Card {
                            x,
                            y,
                            w,
                            h,
                            title: _,
                            body,
                        }
                        | DrawShapeKind::Answer { x, y, w, h, text: body } => {
                            let _ = body;
                            let rrect = D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: *x,
                                    top: *y,
                                    right: x + w,
                                    bottom: y + h,
                                },
                                radiusX: 10.0,
                                radiusY: 10.0,
                            };
                            if let Ok(bg) = rt.CreateSolidColorBrush(&palette::D2D_SURFACE, None) {
                                rt.FillRoundedRectangle(&rrect, &bg);
                            }
                            rt.DrawRoundedRectangle(&rrect, &brush, 1.5, None);
                            let content = match &item.kind {
                                DrawShapeKind::Card { title, body, .. } => {
                                    format!("{title}\n{body}")
                                }
                                DrawShapeKind::Answer { text, .. } => text.clone(),
                                _ => String::new(),
                            };
                            if let Ok(fg) = rt.CreateSolidColorBrush(&palette::D2D_WHITE, None) {
                                let wide: Vec<u16> = content.encode_utf16().collect();
                                let text_rect = D2D_RECT_F {
                                    left: x + 12.0,
                                    top: y + 10.0,
                                    right: x + w - 12.0,
                                    bottom: y + h - 10.0,
                                };
                                rt.DrawText(
                                    &wide,
                                    &self.text_format,
                                    &text_rect,
                                    &fg,
                                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                                    Default::default(),
                                );
                            }
                        }
                        DrawShapeKind::Pen { points } => {
                            for pair in points.windows(2) {
                                rt.DrawLine(
                                    Vector2 {
                                        X: pair[0].0,
                                        Y: pair[0].1,
                                    },
                                    Vector2 {
                                        X: pair[1].0,
                                        Y: pair[1].1,
                                    },
                                    &brush,
                                    2.0,
                                    None,
                                );
                            }
                        }
                        DrawShapeKind::Marker { points, width } => {
                            for pair in points.windows(2) {
                                rt.DrawLine(
                                    Vector2 {
                                        X: pair[0].0,
                                        Y: pair[0].1,
                                    },
                                    Vector2 {
                                        X: pair[1].0,
                                        Y: pair[1].1,
                                    },
                                    &brush,
                                    *width,
                                    None,
                                );
                            }
                        }
                        DrawShapeKind::Erase { .. } | DrawShapeKind::Clear => {}
                    }
                }
            }

            // 2. Companion Drop HUD indicator in the bottom-right corner with glowing cyan ring.
            let drop_x = (width as f32 - 36.0).max(24.0);
            let drop_y = (height as f32 - 64.0).max(24.0);
            if let Ok(halo_brush) = rt.CreateSolidColorBrush(&palette::D2D_CYAN_GLOW, None) {
                let halo = D2D1_ELLIPSE {
                    point: Vector2 {
                        X: drop_x,
                        Y: drop_y,
                    },
                    radiusX: 21.0,
                    radiusY: 21.0,
                };
                rt.DrawEllipse(&halo, &halo_brush, 2.0, None);
            }
            if let Ok(drop_brush) = rt.CreateSolidColorBrush(&drop_state.color(), None) {
                let outer = D2D1_ELLIPSE {
                    point: Vector2 {
                        X: drop_x,
                        Y: drop_y,
                    },
                    radiusX: 15.0,
                    radiusY: 15.0,
                };
                rt.FillEllipse(&outer, &drop_brush);
            }

            // 3. Anti-spoof ConfirmPill centered near top edge when visible.
            if confirm_pill.visible {
                let pw = 420.0_f32.min(width as f32 - 40.0).max(240.0);
                let px = (width as f32 - pw) * 0.5;
                let py = 28.0_f32;
                let rrect = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: px,
                        top: py,
                        right: px + pw,
                        bottom: py + 64.0,
                    },
                    radiusX: 14.0,
                    radiusY: 14.0,
                };
                if let Ok(bg) = rt.CreateSolidColorBrush(&palette::D2D_SURFACE, None) {
                    rt.FillRoundedRectangle(&rrect, &bg);
                }
                let border_color = if confirm_pill.settle_progress(now) >= 1.0 {
                    palette::D2D_CYAN
                } else {
                    palette::D2D_AMBER
                };
                if let Ok(border) = rt.CreateSolidColorBrush(&border_color, None) {
                    rt.DrawRoundedRectangle(&rrect, &border, 2.0, None);
                }
                if let Ok(fg) = rt.CreateSolidColorBrush(&palette::D2D_WHITE, None) {
                    let text = format!(
                        "{}\n[{}]  [{}]",
                        confirm_pill.prompt, confirm_pill.approve_label, confirm_pill.deny_label
                    );
                    let wide: Vec<u16> = text.encode_utf16().collect();
                    let text_rect = D2D_RECT_F {
                        left: px + 16.0,
                        top: py + 10.0,
                        right: px + pw - 16.0,
                        bottom: py + 56.0,
                    };
                    rt.DrawText(
                        &wide,
                        &self.title_format,
                        &text_rect,
                        &fg,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                        Default::default(),
                    );
                }
            }

            let res = rt.EndDraw(None, None);
            if res.is_err() {
                // Force target recreation after device loss / display change.
                self.render_target = None;
            }
            res
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_pill_enforces_settle_and_anti_spoof() {
        let t0 = Instant::now();
        let mut pill = ConfirmPillState::default();
        assert_eq!(
            pill.check_decision(t0, 0),
            Err(ConfirmRejectReason::NotVisible)
        );

        pill.show("c-1", "Allow Drive click?", t0);
        // Reject synthetic agent input even after settle time.
        assert_eq!(
            pill.check_decision(t0 + Duration::from_secs(2), AGENT_INPUT_TAG),
            Err(ConfirmRejectReason::SyntheticInput)
        );
        // Reject clicks during the 0.5s settle window.
        assert_eq!(
            pill.check_decision(t0 + Duration::from_millis(250), 0),
            Err(ConfirmRejectReason::Settling)
        );
        // Accept real user click once settled.
        assert_eq!(pill.check_decision(t0 + Duration::from_millis(500), 0), Ok(()));
        assert!(pill.settle_progress(t0 + Duration::from_millis(250)) < 0.6);
        assert_eq!(pill.settle_progress(t0 + Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn draw_queue_ttl_fade_and_clear_erase() {
        let t0 = Instant::now();
        let mut queue = DrawQueue::new();
        queue.push(DrawItem::new(
            "b1",
            DrawShapeKind::Box {
                x: 100.0,
                y: 100.0,
                w: 40.0,
                h: 40.0,
            },
            palette::D2D_BLUE,
            Duration::from_millis(1000),
            t0,
        ));
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.items()[0].alpha_at(t0 + Duration::from_millis(100)), 1.0);
        let faded = queue.items()[0].alpha_at(t0 + Duration::from_millis(750));
        assert!(faded > 0.0 && faded < 1.0, "expected fade alpha, got {faded}");
        assert_eq!(queue.items()[0].alpha_at(t0 + Duration::from_millis(1000)), 0.0);

        queue.prune(t0 + Duration::from_millis(1001));
        assert!(queue.is_empty());

        queue.push(DrawItem::new(
            "c1",
            DrawShapeKind::Circle {
                cx: 50.0,
                cy: 50.0,
                radius: 20.0,
            },
            palette::D2D_GREEN,
            Duration::from_secs(5),
            t0,
        ));
        queue.push(DrawItem::new(
            "e1",
            DrawShapeKind::Erase {
                x: 52.0,
                y: 52.0,
                radius: 15.0,
            },
            palette::D2D_TRANSPARENT,
            Duration::from_secs(1),
            t0,
        ));
        assert!(queue.is_empty());
    }
}
