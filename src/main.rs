//! arc-browser — multicall CLI over installed browsers.
use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

const BROWSERS: &[&str] = &[
    "firefox",
    "google-chrome",
    "chromium",
    "chromium-browser",
    "brave-browser",
    "zen-browser",
];

fn try_run(args: &[OsString]) -> ExitCode {
    for b in BROWSERS {
        match arc_browser::run_backend(b, args) {
            Ok(Some(st)) => return ExitCode::from(if st.success() { 0 } else { 1 }),
            Ok(None) => continue,
            Err(e) => {
                eprintln!("arc-browser: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    eprintln!(
        "arc-browser: no browser found (tried: {})",
        BROWSERS.join(", ")
    );
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let mut args: Vec<OsString> = env::args_os().skip(1).collect();
    // argv0 dispatch: firefox/chrome/etc. invoked via symlink name
    let argv0 = env::args().next().unwrap_or_default();
    let base = std::path::Path::new(&argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if base != "SigmaOS-arc-browser" && base != "arc-browser" && !base.is_empty() {
        if let Some(b) = arc_browser::find_backend(base) {
            return match std::process::Command::new(b).args(&args).status() {
                Ok(st) => ExitCode::from(if st.success() { 0 } else { 1 }),
                Err(e) => {
                    eprintln!("arc-browser: {e}");
                    ExitCode::FAILURE
                }
            };
        }
    }
    // subcommand: arc-browser firefox --private ...
    if !args.is_empty() {
        let first = args[0].to_string_lossy().to_string();
        if BROWSERS.contains(&first.as_str()) {
            args.remove(0);
            return match arc_browser::run_backend(&first, &args) {
                Ok(Some(st)) => ExitCode::from(if st.success() { 0 } else { 1 }),
                Ok(None) => {
                    eprintln!("arc-browser: backend '{first}' not found");
                    ExitCode::FAILURE
                }
                Err(e) => {
                    eprintln!("arc-browser: {e}");
                    ExitCode::FAILURE
                }
            };
        }
    }
    if args.is_empty() {
        eprintln!(
            "usage: arc-browser [firefox|google-chrome|chromium|brave-browser] [url-or-args]"
        );
        eprintln!("       arc-browser --version");
        return ExitCode::from(2);
    }
    try_run(&args)
}
