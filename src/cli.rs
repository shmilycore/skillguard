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

Supported skill forms:
  SKILL.md packages (full audit) and standalone executables/scripts
  (.exe .dll .bat .cmd .ps1 .sh .py .js .jar, native ELF/Mach-O binaries...)
  audited via embedded strings — security rules only.

Usage:
  skillguard scan <path> [options]   scan one skill, or a tree of skills
  skillguard report <path> [options] scan and open an HTML report in the browser
  skillguard rules [--format text|json] [--path <dir>]
  skillguard version

Double-clicking skillguard.exe opens an interactive scan (no arguments, no
terminal needed): drop a folder in, get an HTML report in your browser.

Scan options:
  --format text|json|markdown|html  output format (default: text)
  --output, -o <file>           write the report to a file
  --compare <file>              previous JSON report to diff against
                                (trend section in --format html)
  --fail-on <severity>          exit 1 on NEW findings at/above severity:
                                none|info|low|medium|high|critical
                                (default: medium, or the `fail_on` in
                                .skillguard.toml)
  --exclude <glob>              skip paths containing this substring/glob
                                (repeatable)
  --ignore-rule <id>            skip a rule entirely (repeatable)
  --config <file>               explicit .skillguard.toml path
  --no-config                   ignore .skillguard.toml / .skillguard/rules/
  --baseline <file>             baseline file: only findings NOT in the
                                baseline fail the gate
  --update-baseline             rewrite the baseline file from this scan
                                (implies a zero exit code)
  --quiet, -q                   suppress the report body
  --no-color                    disable ANSI colours

Project files:
  .skillguard.toml              fail_on, baseline, ignore_rules, exclude,
                                [severity] overrides
  .skillguard/rules/*.toml      custom rules (id/title/description/remediation/
                                severity/pattern, optional suffixes)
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
        "report" => cmd_report(&args[i + 1..], out, err),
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
    let mut path: Option<String> = None;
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
            "--path" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: --path needs a value");
                    return EXIT_USAGE;
                }
                path = Some(args[i].clone());
            }
            s if s.starts_with("--path=") => {
                path = Some(s["--path=".len()..].to_string());
            }
            other => {
                let _ = writeln!(err, "error: unknown option {other:?}");
                return EXIT_USAGE;
            }
        }
        i += 1;
    }

    let rules = all_rules();
    // Custom rules from `.skillguard/rules/*.toml` (discovered via --path).
    let mut custom: Vec<crate::config::CustomRule> = Vec::new();
    if let Some(p) = &path {
        match crate::config::load(None, std::path::Path::new(p), false) {
            Ok(cfg) => custom = cfg.custom_rules,
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                return EXIT_USAGE;
            }
        }
    }

    if fmt == "json" {
        let mut payload = String::from("[");
        let mut first = true;
        for r in rules
            .iter()
            .map(|r| {
                (
                    r.id,
                    r.title,
                    r.category.as_str(),
                    r.severity.as_str(),
                    r.description,
                    r.remediation,
                )
            })
            .chain(custom.iter().map(|r| {
                (
                    r.id.as_str(),
                    r.title.as_str(),
                    r.category.as_str(),
                    r.severity.as_str(),
                    r.description.as_str(),
                    r.remediation.as_str(),
                )
            }))
        {
            if !first {
                payload.push(',');
            }
            first = false;
            payload.push_str(&format!(
                "\n  {{\n    \"id\": {},\n    \"title\": {},\n    \"category\": \"{}\",\n    \"severity\": \"{}\",\n    \"description\": {},\n    \"remediation\": {}\n  }}",
                json_escape(r.0),
                json_escape(r.1),
                r.2,
                r.3,
                json_escape(r.4),
                json_escape(r.5),
            ));
        }
        payload.push_str("\n]\n");
        let _ = write!(out, "{payload}");
        return EXIT_OK;
    }
    let width = rules
        .iter()
        .map(|r| r.id.len())
        .chain(custom.iter().map(|r| r.id.len()))
        .max()
        .unwrap_or(6)
        + 2;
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
    for r in &custom {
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
    let _ = writeln!(out, "\n{} rules", rules.len() + custom.len());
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
    fail_on: Option<String>,
    exclude: Vec<String>,
    ignore_rules: Vec<String>,
    quiet: bool,
    no_color: bool,
    config: Option<String>,
    no_config: bool,
    baseline: Option<String>,
    update_baseline: bool,
    compare: Option<String>,
}

fn cmd_scan(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut parsed = ScanArgs {
        path: None,
        format: "text".to_string(),
        output: None,
        fail_on: None,
        exclude: Vec::new(),
        ignore_rules: Vec::new(),
        quiet: false,
        no_color: false,
        config: None,
        no_config: false,
        baseline: None,
        update_baseline: false,
        compare: None,
    };

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--format" | "--output" | "-o" | "--fail-on" | "--exclude" | "--ignore-rule"
            | "--config" | "--baseline" | "--compare" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: {a} needs a value");
                    return EXIT_USAGE;
                }
                let val = args[i].clone();
                match a {
                    "--format" => parsed.format = val,
                    "--output" | "-o" => parsed.output = Some(val),
                    "--fail-on" => parsed.fail_on = Some(val),
                    "--exclude" => parsed.exclude.push(val),
                    "--ignore-rule" => parsed.ignore_rules.push(val),
                    "--config" => parsed.config = Some(val),
                    "--baseline" => parsed.baseline = Some(val),
                    "--compare" => parsed.compare = Some(val),
                    _ => unreachable!(),
                }
            }
            "--quiet" | "-q" => parsed.quiet = true,
            "--no-color" => parsed.no_color = true,
            "--no-config" => parsed.no_config = true,
            "--update-baseline" => parsed.update_baseline = true,
            "--help" | "-h" => {
                let _ = write!(out, "{HELP}");
                return EXIT_OK;
            }
            s if s.starts_with("--format=") => parsed.format = s["--format=".len()..].to_string(),
            s if s.starts_with("--output=") => {
                parsed.output = Some(s["--output=".len()..].to_string())
            }
            s if s.starts_with("--fail-on=") => {
                parsed.fail_on = Some(s["--fail-on=".len()..].to_string())
            }
            s if s.starts_with("--exclude=") => {
                parsed.exclude.push(s["--exclude=".len()..].to_string())
            }
            s if s.starts_with("--ignore-rule=") => parsed
                .ignore_rules
                .push(s["--ignore-rule=".len()..].to_string()),
            s if s.starts_with("--config=") => {
                parsed.config = Some(s["--config=".len()..].to_string())
            }
            s if s.starts_with("--baseline=") => {
                parsed.baseline = Some(s["--baseline=".len()..].to_string())
            }
            s if s.starts_with("--compare=") => {
                parsed.compare = Some(s["--compare=".len()..].to_string())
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

    // Resolve the project config first: it can supply fail_on and baseline.
    let target = Path::new(&path);
    let config = match crate::config::load(
        parsed.config.as_deref().map(Path::new),
        target,
        parsed.no_config,
    ) {
        Ok(c) => c,
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            return EXIT_USAGE;
        }
    };

    let fail_on = parsed
        .fail_on
        .clone()
        .or_else(|| {
            config.fail_on.map(|f| match f {
                crate::config::FailOn::Never => "none".to_string(),
                crate::config::FailOn::Level(s) => s.as_str().to_string(),
            })
        })
        .unwrap_or_else(|| "medium".to_string());
    if !["none", "info", "low", "medium", "high", "critical"].contains(&fail_on.as_str()) {
        let _ = writeln!(
            err,
            "error: unknown --fail-on value {fail_on:?}; expected none|info|low|medium|high|critical"
        );
        return EXIT_USAGE;
    }

    // Baseline path: --baseline > config.baseline > default (when updating).
    let baseline_path: Option<std::path::PathBuf> = parsed
        .baseline
        .as_deref()
        .map(std::path::PathBuf::from)
        .or_else(|| config.baseline.clone())
        .or_else(|| {
            if parsed.update_baseline {
                Some(std::path::PathBuf::from(".skillguard-baseline.json"))
            } else {
                None
            }
        });

    let baseline = if parsed.update_baseline {
        None // comparing against itself would hide everything
    } else {
        match &baseline_path {
            Some(p) if p.is_file() => match crate::baseline::load(p) {
                Ok(b) => Some(b),
                Err(e) => {
                    let _ = writeln!(err, "error: {e}");
                    return EXIT_USAGE;
                }
            },
            Some(p) => {
                let _ = writeln!(
                    err,
                    "error: baseline file not found: {} (run --update-baseline to create it)",
                    p.display()
                );
                return EXIT_USAGE;
            }
            None => None,
        }
    };

    let opts = crate::scanner::ScanOptions {
        exclude: parsed.exclude.clone(),
        no_config: parsed.no_config,
        config_path: parsed.config.as_deref().map(std::path::PathBuf::from),
        baseline: baseline.clone(),
        ignore_rules: parsed.ignore_rules.clone(),
    };

    let result = match scan_path(target, &opts) {
        Ok(r) => r,
        Err(msg) => {
            let _ = writeln!(err, "error: {msg}");
            return EXIT_USAGE;
        }
    };

    if parsed.update_baseline {
        let p = match &baseline_path {
            Some(p) => p.clone(),
            None => std::path::PathBuf::from(".skillguard-baseline.json"),
        };
        let findings: Vec<crate::models::Finding> = result
            .skills
            .iter()
            .flat_map(|s| s.findings.iter().cloned())
            .collect();
        let bl = crate::baseline::from_findings(&findings);
        if let Err(e) = crate::baseline::write(&p, &bl) {
            let _ = writeln!(err, "error: {e}");
            return EXIT_USAGE;
        }
        let _ = writeln!(
            out,
            "baseline written to {} ({} finding{})",
            p.display(),
            findings.len(),
            if findings.len() == 1 { "" } else { "s" }
        );
        return EXIT_OK;
    }

    // Trend comparison data (HTML reports only).
    let compare = match &parsed.compare {
        Some(p) => {
            if !matches!(parsed.format.as_str(), "html" | "htm") {
                let _ = writeln!(err, "error: --compare only applies to --format html");
                return EXIT_USAGE;
            }
            let text = match std::fs::read_to_string(p) {
                Ok(t) => t,
                Err(e) => {
                    let _ = writeln!(err, "error: cannot read compare report {p}: {e}");
                    return EXIT_USAGE;
                }
            };
            match crate::report::parse_compare(&text) {
                Ok(c) => Some(c),
                Err(e) => {
                    let _ = writeln!(err, "error: {p}: {e}");
                    return EXIT_USAGE;
                }
            }
        }
        None => None,
    };

    let color = if parsed.no_color || parsed.output.is_some() {
        Some(false)
    } else {
        None
    };
    let report = render(&result, &parsed.format, color, compare.as_ref());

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

    exit_code(&result, &fail_on)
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
            if finding.baselined {
                continue;
            }
            if finding.severity.rank() >= threshold.rank() {
                return EXIT_FINDINGS;
            }
        }
    }
    EXIT_OK
}

// ---------------------------------------------------------------------------
// `report` command + double-click interactive mode
// ---------------------------------------------------------------------------

fn cmd_report(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut path: Option<String> = None;
    let mut output: Option<String> = None;
    let mut compare: Option<String> = None;
    let mut open = true;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--output" | "-o" | "--compare" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: {a} needs a value");
                    return EXIT_USAGE;
                }
                let val = args[i].clone();
                match a {
                    "--output" | "-o" => output = Some(val),
                    "--compare" => compare = Some(val),
                    _ => unreachable!(),
                }
            }
            "--no-open" => open = false,
            "--help" | "-h" => {
                let _ = write!(out, "{HELP}");
                return EXIT_OK;
            }
            s if s.starts_with("--output=") => output = Some(s["--output=".len()..].to_string()),
            s if s.starts_with("--compare=") => compare = Some(s["--compare=".len()..].to_string()),
            s if s.starts_with('-') => {
                let _ = writeln!(err, "error: unknown option {s:?}");
                return EXIT_USAGE;
            }
            _ => {
                if path.is_some() {
                    let _ = writeln!(err, "error: unexpected argument {a:?}");
                    return EXIT_USAGE;
                }
                path = Some(a.to_string());
            }
        }
        i += 1;
    }

    let path = match path {
        Some(p) => p,
        None => {
            let _ = writeln!(err, "error: report requires a path argument");
            return EXIT_USAGE;
        }
    };

    match write_html_report(Path::new(&path), output.as_deref(), compare.as_deref()) {
        Ok(report_path) => {
            let _ = writeln!(out, "report written to {}", report_path.display());
            if open {
                open_in_browser(&report_path);
            }
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            EXIT_USAGE
        }
    }
}

/// Scan `target`, render HTML (optionally diffing `compare`), write it next to
/// the target (or to `output`), and return the file path.
fn write_html_report(
    target: &Path,
    output: Option<&str>,
    compare: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let opts = crate::scanner::ScanOptions::default();
    let result = scan_path(target, &opts)?;
    let cmp = match compare {
        Some(p) => {
            let text = std::fs::read_to_string(p)
                .map_err(|e| format!("cannot read compare report {p}: {e}"))?;
            Some(crate::report::parse_compare(&text)?)
        }
        None => None,
    };
    let html = render(&result, "html", Some(false), cmp.as_ref());
    let report_path = match output {
        Some(o) => std::path::PathBuf::from(o),
        None => {
            let base = if target.is_dir() {
                target.to_path_buf()
            } else {
                target
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
            };
            base.join("skillguard-report.html")
        }
    };
    if let Some(parent) = report_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(&report_path, html)
        .map_err(|e| format!("cannot write {}: {e}", report_path.display()))?;
    Ok(report_path)
}

/// Open a file with the platform's default handler (best-effort).
fn open_in_browser(path: &Path) {
    let s = path.display().to_string();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&s).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&s).spawn();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(&s).spawn();
}

fn wait_for_enter(out: &mut dyn Write) {
    let _ = writeln!(out);
    let _ = writeln!(out, "按回车退出…");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

/// Double-click entry: prompt for a folder (or use `SKILLGUARD_SCAN_DIR`),
/// scan it, open the HTML report, and keep the window open.
pub fn run_interactive(out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let _ = writeln!(out, "skillguard {VERSION} — Agent Skill 安全审计");
    let _ = writeln!(out);

    // Automation hook (used by tests; undocumented): pre-answer + no waiting.
    let preset = std::env::var("SKILLGUARD_SCAN_DIR").ok();
    let no_wait = std::env::var("SKILLGUARD_NO_WAIT").is_ok();

    let target = match preset {
        Some(d) => d,
        None => {
            let _ = writeln!(
                out,
                "把要扫描的技能文件夹或技能文件拖进这个窗口（或输入路径），按回车开始扫描："
            );
            let _ = writeln!(
                out,
                "（skillguard 自身的程序会自动跳过；直接回车 = 扫描当前目录）"
            );
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_err() {
                let _ = writeln!(err, "error: 无法读取输入");
                return EXIT_USAGE;
            }
            let trimmed = line.trim().trim_matches('"').trim().to_string();
            if trimmed.is_empty() {
                std::env::current_dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| ".".to_string())
            } else {
                trimmed
            }
        }
    };

    let target_path = Path::new(&target);
    if !target_path.exists() {
        let _ = writeln!(err, "error: 路径不存在：{target}");
        if !no_wait {
            wait_for_enter(out);
        }
        return EXIT_USAGE;
    }

    let _ = writeln!(out, "正在扫描 {target} …");
    match write_html_report(target_path, None, None) {
        Ok(report_path) => {
            let _ = writeln!(out, "报告已生成：{}", report_path.display());
            // Automation hook (used by tests; undocumented).
            if std::env::var("SKILLGUARD_NO_OPEN").is_err() {
                let _ = writeln!(out, "正在默认浏览器中打开…");
                open_in_browser(&report_path);
            }
            if !no_wait {
                wait_for_enter(out);
            }
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            if !no_wait {
                wait_for_enter(out);
            }
            EXIT_USAGE
        }
    }
}
