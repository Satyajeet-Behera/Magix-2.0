#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

fn main() {
    if std::env::args().len() > 1 {
        // Attach to the parent terminal in release GUI-subsystem builds so CLI
        // commands (`doctor`, `--self-test`, `probe`, `--help`) write output cleanly.
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    let raw: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = freefall_windows::run_from_raw_args(&raw) {
        eprintln!("error: {err}");
        std::process::exit(freefall_client_core::runner::exit_code(Err(err)));
    }
}
