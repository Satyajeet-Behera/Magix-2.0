fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = freefall_windows::run_from_raw_args(&raw) {
        eprintln!("error: {err}");
        std::process::exit(freefall_client_core::runner::exit_code(Err(err)));
    }
}
