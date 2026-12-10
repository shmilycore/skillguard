//! Command-line interface for skillguard.

use std::io::Write;
use std::path::Path;

use crate::models::Severity;
use crate::report::render;
use crate::rules::all_rules;
use crate::scanner::scan_path;
use crate::VERSION;

pub const EXIT_OK: i32 = 0;
pub const EXIT_FINDINGS: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

const HELP: &str = "\
skillguard - Security & quality auditor for Agent Skills (SKILL.md packages).
Finds credential leakage, dangerous commands, prompt-injection patterns and
description/code mismatches.

Usage:
  skillguard scan <path> [options]   scan one skill, or a tree of skills
  skillguard rules [--format text|json]
  skillguard version

Scan options:
  --format text|json|markdown   output format (default: text)
  --output, -o <file>           write the report to a file
  --fail-on <severity>          exit 1 on findings at/above severity:
                                none|low|medium|high|critical (default: medium)
  --exclude <glob>              skip paths containing this substring/glob
                                (repeatable)
  --quiet, -q                   suppress the report body
  --no-color                    disable ANSI colours
";

/// Run the CLI. `args` excludes the program name.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.is_empty() {
        let _ = write!(out, "{HELP}");
        return EXIT_USAGE;
    }

    // Global flags before the subcommand.
    if matches!(args[0].as_str(), "--version" | "-V") {
        let _ = writeln!(out, "skillguard {VERSION}");
        return EXIT_OK;
    }
    if matches!(args[0].as_str(), "--help" | "-h") {
        let _ = write!(out, "{HELP}");
        return EXIT_OK;
    }
    let i = 0usize;

    match args[i].as_str() {
        "version" => {
            let _ = writeln!(out, "skillguard {VERSION}");
            EXIT_OK
        }
        "rules" => cmd_rules(&args[i + 1..], out, err),
        "scan" => cmd_scan(&args[i + 1..], out, err),
        "help" | "--help" | "-h" => {
            let _ = write!(out, "{HELP}");
            EXIT_OK
        }
        other => {
            let _ = writeln!(err, "error: unknown command {other:?}");
            let _ = write!(err, "{HELP}");
            EXIT_USAGE
        }
    }
}

fn cmd_rules(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut fmt = "text".to_string();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: --format needs a value");
                    return EXIT_USAGE;
                }
                fmt = args[i].clone();
            }
            s if s.starts_with("--format=") => {
                fmt = s["--format=".len()..].to_string();
            }
            other => {
                let _ = writeln!(err, "error: unknown option {other:?}");
                return EXIT_USAGE;
            }
        }
        i += 1;
    }

    let rules = all_rules();
    if fmt == "json" {
        let mut payload = String::from("[");
        for (idx, r) in rules.iter().enumerate() {
            if idx > 0 {
                payload.push(',');
            }
            payload.push_str(&format!(
                "\n  {{\n    \"id\": \"{}\",\n    \"title\": {},\n    \"category\": \"{}\",\n    \"severity\": \"{}\",\n    \"description\": {},\n    \"remediation\": {}\n  }}",
                r.id,
                json_escape(r.title),
                r.category.as_str(),
                r.severity.as_str(),
                json_escape(r.description),
                json_escape(r.remediation),
            ));
        }
        payload.push_str("\n]\n");
        let _ = write!(out, "{payload}");
        return EXIT_OK;
    }
    let width = rules.iter().map(|r| r.id.len()).max().unwrap_or(6) + 2;
    for r in &rules {
        let _ = writeln!(
            out,
            "{:<width$}{:<9}{:<13}{}",
            r.id,
            r.severity.as_str().to_uppercase(),
            r.category.as_str(),
            r.title,
            width = width
        );
    }
    let _ = writeln!(out, "\n{} rules", rules.len());
    EXIT_OK
}

fn json_escape(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct ScanArgs {
    path: Option<String>,
    format: String,
    output: Option<String>,
    fail_on: String,
    exclude: Vec<String>,
    quiet: bool,
    no_color: bool,
}

fn cmd_scan(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut parsed = ScanArgs {
        path: None,
        format: "text".to_string(),
        output: None,
        fail_on: "medium".to_string(),
        exclude: Vec::new(),
        quiet: false,
        no_color: false,
    };

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--format" | "--output" | "-o" | "--fail-on" | "--exclude" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: {a} needs a value");
                    return EXIT_USAGE;
                }
                let val = args[i].clone();
                match a {
                    "--format" => parsed.format = val,
                    "--output" | "-o" => parsed.output = Some(val),
                    "--fail-on" => parsed.fail_on = val,
                    "--exclude" => parsed.exclude.push(val),
                    _ => unreachable!(),
                }
            }
            "--quiet" | "-q" => parsed.quiet = true,
            "--no-color" => parsed.no_color = true,
            "--help" | "-h" => {
                let _ = write!(out, "{HELP}");
                return EXIT_OK;
            }
            s if s.starts_with("--format=") => parsed.format = s["--format=".len()..].to_string(),
            s if s.starts_with("--output=") => {
                parsed.output = Some(s["--output=".len()..].to_string())
            }
            s if s.starts_with("--fail-on=") => {
                parsed.fail_on = s["--fail-on=".len()..].to_string()
            }
            s if s.starts_with("--exclude=") => {
                parsed.exclude.push(s["--exclude=".len()..].to_string())
            }
            s if s.starts_with('-') => {
                let _ = writeln!(err, "error: unknown option {s:?}");
                return EXIT_USAGE;
            }
            _ => {
                if parsed.path.is_some() {
                    let _ = writeln!(err, "error: unexpected argument {a:?}");
                    return EXIT_USAGE;
                }
                parsed.path = Some(a.to_string());
            }
        }
        i += 1;
    }

    let path = match parsed.path {
        Some(p) => p,
        None => {
            let _ = writeln!(err, "error: scan requires a path argument");
            let _ = write!(err, "{HELP}");
            return EXIT_USAGE;
        }
    };
    if !["none", "low", "medium", "high", "critical"].contains(&parsed.fail_on.as_str()) {
        let _ = writeln!(
            err,
            "error: unknown --fail-on value {:?}; expected none|low|medium|high|critical",
            parsed.fail_on
        );
        return EXIT_USAGE;
    }

    let result = match scan_path(Path::new(&path), &parsed.exclude, None) {
        Ok(r) => r,
        Err(msg) => {
            let _ = writeln!(err, "error: {msg}");
            return EXIT_USAGE;
        }
    };

    let color = if parsed.no_color || parsed.output.is_some() {
        Some(false)
    } else {
        None
    };
    let report = render(&result, &parsed.format, color);

    if let Some(out_path) = &parsed.output {
        let p = Path::new(out_path);
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        if let Err(e) = std::fs::write(p, &report) {
            let _ = writeln!(err, "error: cannot write {}: {e}", out_path);
            return EXIT_USAGE;
        }
        if !parsed.quiet {
            let _ = writeln!(out, "report written to {out_path}");
        }
    } else if !parsed.quiet {
        let _ = writeln!(out, "{report}");
    }

    exit_code(&result, &parsed.fail_on)
}

fn exit_code(result: &crate::models::ScanResult, fail_on: &str) -> i32 {
    if fail_on == "none" {
        return EXIT_OK;
    }
    let threshold = match Severity::from_string(fail_on) {
        Some(s) => s,
        None => return EXIT_USAGE,
    };
    for skill in &result.skills {
        for finding in &skill.findings {
            if finding.severity.rank() >= threshold.rank() {
                return EXIT_FINDINGS;
            }
        }
    }
    EXIT_OK
}
