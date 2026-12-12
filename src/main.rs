//! skillguard — security & quality auditor for Agent Skills (SKILL.md).

use std::io::{IsTerminal, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();

    // Double-click launch: no arguments and both std streams are consoles.
    // Route to the interactive scanner instead of flashing help and exiting.
    let double_click = args.is_empty() && std::io::stdin().is_terminal() && stdout.is_terminal();

    let code = if double_click {
        skillguard::cli::run_interactive(&mut out, &mut err)
    } else {
        skillguard::cli::run(&args, &mut out, &mut err)
    };
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code);
}
