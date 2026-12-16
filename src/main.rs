//! skillguard — security & quality auditor for Agent Skills.
//!
//! No arguments: open the native GUI window (double-click experience).
//! With arguments: the CLI, attached to the calling terminal.

// Release builds are windowed (no console flash on double-click). Debug
// builds keep the console for logging.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        if let Err(e) = skillguard::gui::run() {
            eprintln!("skillguard: {e}");
            std::process::exit(1);
        }
        return;
    }

    // CLI usage from a terminal: the release binary is a windowed-subsystem
    // app, so attach to the parent console for stdout/stderr to show up.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }

    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    let code = skillguard::cli::run(&args, &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code);
}
