//! Magix Windows native client library.
//!
//! Combines:
//! - Ported OS backends (`win`, `uia`, `keys`, `winlist`, `frame`, `hooks`, `background`, `brain`)
//! - Phase 3 security & I/O modules (`credman`, `privacy_mask`, `audio`, `keycheck`, `open_copy`)
//! - Pure Win32 + Direct2D/DirectWrite GUI (`ui`)

pub mod audio;
pub mod background;
pub mod brain;
pub mod credman;
pub mod frame;
pub mod hooks;
pub mod keycheck;
pub mod keys;
pub mod open_copy;
pub mod privacy_mask;
pub mod ui;
pub mod uia;
pub mod win;
pub mod winlist;

use std::path::Path;

use freefall_client_core::privacy::TargetBinding;
use freefall_client_core::protocol::{DEFAULT_BRAIN_URL, Mode};
use freefall_client_core::runner::{self, Args, RunHooks};
use freefall_client_core::{consent, fakes};

pub const CLIENT_NAME: &str = concat!("magix-windows/", env!("CARGO_PKG_VERSION"));

/// Windows-specific CLI wrapper around `freefall_client_core::runner::Args`.
#[derive(Debug, Clone)]
pub struct WinArgs {
    pub core: Args,
    pub exclude_apps: Vec<String>,
    pub doctor: bool,
    pub probe: bool,
    pub ax_dump: bool,
    pub self_test: bool,
    pub headless: bool,
    pub show_help: bool,
}

pub fn parse_win_args(raw: &[String]) -> Result<WinArgs, String> {
    let mut core_raw = Vec::new();
    let mut exclude_apps = Vec::new();
    let mut doctor = false;
    let mut probe = false;
    let mut ax_dump = false;
    let mut self_test = false;
    let mut headless = false;
    let mut show_help = false;

    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "doctor" => doctor = true,
            "probe" => probe = true,
            "ax" => ax_dump = true,
            "--self-test" => self_test = true,
            "--headless" => headless = true,
            "-h" | "--help" => show_help = true,
            "--exclude-app" => {
                i += 1;
                let val = raw
                    .get(i)
                    .ok_or_else(|| "--exclude-app requires a process or window pattern".to_string())?;
                if !val.trim().is_empty() {
                    exclude_apps.push(val.trim().to_string());
                }
            }
            other => core_raw.push(other.to_string()),
        }
        i += 1;
    }

    let core = if doctor || probe || ax_dump || self_test || show_help {
        Args {
            brain: DEFAULT_BRAIN_URL.to_string(),
            fake: false,
            mode: Mode::DryRun,
            private: None,
            text: None,
            seconds: 10,
            yes: false,
        }
    } else {
        runner::parse_args(&core_raw)?
    };

    Ok(WinArgs {
        core,
        exclude_apps,
        doctor,
        probe,
        ax_dump,
        self_test,
        headless,
        show_help,
    })
}

pub fn print_help() {
    println!(
        "{CLIENT_NAME} - Magix Native Windows client (Win32 + Direct2D, zero Electron/WebView2)\n\
         \n\
         USAGE:\n\
           freefall-windows.exe                 Launch tray + Command Box GUI\n\
           freefall-windows.exe doctor          Check display, desktop, audio, CredMan, and brain\n\
           freefall-windows.exe probe           List visible windows and elevated/UIPI flags\n\
           freefall-windows.exe ax              Inspect UIA accessibility target status\n\
           freefall-windows.exe --self-test     Run fast non-interactive readiness checks\n\
           freefall-windows.exe [OPTIONS]       Run headless client session\n\
         \n\
         OPTIONS:\n\
           --fake                     Use fixture frame & fake OS backends\n\
           --brain ws://HOST:PORT/v1/session   Brain WebSocket URL (loopback only)\n\
           --text \"REQUEST\"           Send one request and wait\n\
           --mode dry-run|background|guide     Session mode (default: dry-run)\n\
           --private APP              Restrict Private mode to one app\n\
           --exclude-app PATTERN      Mask matching sensitive window titles/processes black\n\
           --seconds N                Run duration / timeout\n\
           --yes                      Accept disclosure recipients non-interactively\n\
           --headless                 Force CLI mode even with default flags\n\
           -h, --help                 Show this help"
    );
}

/// Prints a concise diagnostics report without leaking any secrets.
pub fn run_doctor(exclude_apps: &[String]) -> Result<(), String> {
    win::init()?;
    let desktop = privacy_mask::check_desktop();
    let secure = desktop != privacy_mask::DesktopCheckResult::Normal;
    let exclusions = privacy_mask::AppExclusionList::with_custom(exclude_apps.iter().cloned());
    let audio_inputs = audio::enumerate_input_devices();
    let known_keys = [
        "NVIDIA_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "GEMINI_API_KEY",
        "OPENROUTER_API_KEY",
        "DEEPSEEK_API_KEY",
    ];
    let saved_keys = credman::list_saved_accounts(&known_keys);
    let exe = std::env::current_exe().unwrap_or_else(|_| Path::new("freefall-windows.exe").to_path_buf());
    let bundled_py = brain::bundled_python(&exe);
    let wins = win::probe::windows();
    let elevated_count = wins
        .iter()
        .filter(|(hwnd, _)| privacy_mask::is_elevated_or_protected_window(*hwnd))
        .count();

    println!("Magix Windows Doctor ({CLIENT_NAME})");
    println!("  desktop:        {desktop:?} (frames_held={secure})");
    println!("  exclusions:     {} rules active", exclusions.all_entries().len());
    println!(
        "  windows:        {} visible ({} elevated/UIPI-protected)",
        wins.len(),
        elevated_count
    );
    match audio_inputs {
        Ok(devs) => println!("  audio inputs:   {} device(s)", devs.len()),
        Err(e) => println!("  audio inputs:   unavailable ({e})"),
    }
    println!(
        "  credman keys:   {}",
        if saved_keys.is_empty() {
            "none saved".to_string()
        } else {
            saved_keys.join(", ")
        }
    );
    println!(
        "  python brain:   {}",
        bundled_py
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "not found".to_string())
    );
    Ok(())
}

pub fn run_probe(exclude_apps: &[String]) -> Result<(), String> {
    win::init()?;
    let exclusions = privacy_mask::AppExclusionList::with_custom(exclude_apps.iter().cloned());
    let wins = win::probe::windows();
    println!("Visible windows ({}):", wins.len());
    for (hwnd, info) in wins {
        let title = win::probe::title(hwnd);
        let image = win::probe::image_path(info.owner.pid).unwrap_or_default();
        let excluded = exclusions.is_excluded(&title, &image);
        let elevated = privacy_mask::is_elevated_or_protected_window(hwnd);
        println!(
            "  pid={:<6} image={:<24} excluded={:<5} uipi_admin={:<5} title={}",
            info.owner.pid, image, excluded, elevated, title
        );
    }
    Ok(())
}

pub fn run_ax() -> Result<(), String> {
    win::init()?;
    let wins = win::probe::windows();
    println!(
        "UIA target probe: {} visible top-level window(s). Use --private <app.exe> to read one target tree.",
        wins.len()
    );
    Ok(())
}

pub fn run_self_test(exclude_apps: &[String]) -> Result<(), String> {
    win::init()?;
    let desktop = privacy_mask::check_desktop();
    let exclusions = privacy_mask::AppExclusionList::with_custom(exclude_apps.iter().cloned());
    assert!(!exclusions.all_entries().is_empty());
    let mut ui_state = ui::AppUiState::default();
    let _ = ui_state.request_mode(ui::AppMode::Drive);
    assert_eq!(ui_state.mode, ui::AppMode::DryRun, "Drive requires consent");
    let mut pill = ui::overlay::ConfirmPillState::default();
    let now = std::time::Instant::now();
    pill.show("test-1", "Confirm high-risk action", now);
    assert!(pill.check_decision(now, 0).is_err(), "settle guard must block instant click");
    assert!(
        pill.check_decision(now + ui::overlay::CONFIRM_SETTLE_DURATION, ui::overlay::AGENT_INPUT_TAG)
            .is_err(),
        "anti-spoof guard must block agent-tagged click"
    );
    println!(
        "self-test ok: client={CLIENT_NAME} desktop={desktop:?} exclusions={} confirm_pill=ok",
        exclusions.all_entries().len()
    );
    Ok(())
}

/// Runs a headless session (real backends or `--fake`).
pub fn run_headless(args: &WinArgs) -> Result<(), String> {
    let exe = std::env::current_exe().unwrap_or_else(|_| Path::new("freefall-windows.exe").to_path_buf());
    let ensured = brain::ensure(&args.core.brain, &exe, brain::START_WAIT)?;
    for note in ensured.started.as_ref().map(|b| b.notes()).unwrap_or_default() {
        eprintln!("{note}");
    }

    let mut run_args = args.core.clone();
    run_args.brain = ensured.url.clone();

    let (backends, hooks) = if args.core.fake {
        let target = args.core.private.as_ref().map(|_| TargetBinding {
            pid: 42,
            start_time: 1000,
        });
        let (b, _) = fakes::backends(target);
        (b, RunHooks::fake())
    } else {
        win::init()?;
        if privacy_mask::is_secure_desktop() {
            return Err("frames_held: Windows Secure Desktop (UAC/Lock) is active".into());
        }
        let target = match args.core.private.as_deref() {
            Some(name) => Some(win::find_target(name)?),
            None => None,
        };
        let b = win::backends(target, args.core.mode == Mode::Background)?;
        let hooks = RunHooks {
            consent: Some(consent::Gate::terminal(args.core.yes)),
            ..RunHooks::fake()
        };
        (b, hooks)
    };

    let mut effective_hooks = hooks;
    effective_hooks.owner_token = ensured.owner_token;
    runner::run_with_output(CLIENT_NAME, &run_args, backends, effective_hooks, |line| {
        println!("{line}");
    })
}

/// Launches the lightweight native Win32 + Direct2D tray GUI.
pub fn run_gui(exclude_apps: &[String]) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, TranslateMessage,
    };

    win::init()?;
    let mut ui_state = ui::AppUiState::default();
    let _exclusions = privacy_mask::AppExclusionList::with_custom(exclude_apps.iter().cloned());
    if privacy_mask::is_secure_desktop() {
        ui_state.badge = ui::ConnectionBadge::Held;
        ui_state.disclosure_text = "frames_held: Secure Desktop active".into();
    }

    let overlay_hwnd = ui::overlay::create_overlay_window(None).map_err(|e| e.to_string())?;
    let mut tray = ui::tray::TrayIcon::add(overlay_hwnd, &ui_state.tray_tooltip())
        .map_err(|e| e.to_string())?;
    let box_win = ui::command_box::CommandBoxWindow::create(120, 80, &ui_state)
        .map_err(|e| e.to_string())?;
    let _ = box_win.set_visible(true);

    println!("Magix Windows GUI started ({CLIENT_NAME}). Press Esc twice or quit from tray to exit.");

    unsafe {
        let mut msg = MSG::default();
        loop {
            match hooks::pumped(GetMessageW(&mut msg, None, 0, 0).0) {
                hooks::Pumped::Message => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                hooks::Pumped::Quit | hooks::Pumped::Failed => break,
            }
        }
    }
    tray.remove();
    Ok(())
}

/// Entry dispatch for both CLI flags and default GUI tray mode.
pub fn run_from_raw_args(raw: &[String]) -> Result<(), String> {
    if raw.is_empty() {
        return run_gui(&[]);
    }
    let parsed = parse_win_args(raw)?;
    if parsed.show_help {
        print_help();
        return Ok(());
    }
    if parsed.doctor {
        return run_doctor(&parsed.exclude_apps);
    }
    if parsed.probe {
        return run_probe(&parsed.exclude_apps);
    }
    if parsed.ax_dump {
        return run_ax();
    }
    if parsed.self_test {
        return run_self_test(&parsed.exclude_apps);
    }
    run_headless(&parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_name_matches_magix_version() {
        assert_eq!(CLIENT_NAME, "magix-windows/1.0.0");
    }
}
