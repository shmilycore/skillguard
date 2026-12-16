//! Command-line interface for skillguard.

use std::io::Write;
use std::path::Path;

use crate::models::Severity;
use crate::report::render;
use crate::rules::all_rules;
use crate::scanner::scan_path;
use crate::tui::{BOLD, C_CYAN, C_GREEN, C_RED, DIM, RESET};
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
  skillguard scan <path|url> [options]   scan a skill, a tree, or a remote repo
  skillguard report <path|url> [options] scan and open an HTML report
  skillguard trust <path>                remember a skill you just installed
  skillguard check [path]                re-check trusted skills for changes
  skillguard rules [--format text|json] [--path <dir>]
  skillguard version

Remote targets (needs git; the repo is cloned shallow, scanned, then removed):
  skillguard scan github:owner/repo
  skillguard scan --url https://github.com/owner/repo
  skillguard report github:owner/repo

Double-clicking skillguard.exe opens an interactive scan (no arguments, no
terminal needed): drop a folder in, get an HTML report in your browser.

Every report opens with a traffic-light verdict:
  green  nothing suspicious found, safe to install
  yellow N suspicious points, explained in plain language
  red    secrets / injection found, do not install

Scan options:
  --format text|json|markdown|html  output format (default: text)
  --output, -o <file>           write the report to a file
  --compare <file>              previous JSON report to diff against
                                (trend section in --format html)
  --url <url>                   scan a remote git repository
  --focus security|quality|all  which findings to report (default: all for
                                scan; report & double-click default to
                                security — quality/consistency rules hidden)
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

Trust store (~/.skillguard/trust.json):
  skillguard trust <path>       record the skill's fingerprint + the security
                                findings it already has
  skillguard check              warn when a trusted skill changed AND the
                                change introduced new security findings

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
        "trust" => cmd_trust(&args[i + 1..], out, err),
        "check" => cmd_check(&args[i + 1..], out, err),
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

// ---------------------------------------------------------------------------
// Remote targets (github:owner/repo | https://... | git@...)
// ---------------------------------------------------------------------------

/// True when the argument names a remote git repository rather than a path.
fn is_remote_spec(s: &str) -> bool {
    s.starts_with("github:")
        || s.starts_with("https://")
        || s.starts_with("http://")
        || s.starts_with("git@")
        || s.starts_with("ssh://")
        || s.starts_with("git://")
}

/// `github:owner/repo` -> `https://github.com/owner/repo.git`; else as-is.
fn remote_url(spec: &str) -> String {
    if let Some(rest) = spec.strip_prefix("github:") {
        let rest = rest.trim().trim_end_matches(".git").trim_end_matches('/');
        format!("https://github.com/{rest}.git")
    } else {
        spec.to_string()
    }
}

/// Shallow clone that deletes itself when dropped ("scan and walk away").
struct RemoteClone {
    dir: std::path::PathBuf,
}

impl Drop for RemoteClone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn clone_remote(spec: &str) -> Result<RemoteClone, String> {
    let url = remote_url(spec);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("skillguard-remote-{}-{stamp}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = std::process::Command::new("git")
        .arg("clone")
        .arg("--depth")
        .arg("1")
        .arg("--quiet")
        .arg(&url)
        .arg(&dir)
        .output();
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(
            "远程扫描需要 git（https://git-scm.com/downloads）。本地文件/文件夹扫描不受影响。"
                .to_string(),
        ),
        Err(e) => Err(format!("无法运行 git：{e}")),
        Ok(o) if !o.status.success() => Err(format!(
            "克隆失败（{url}）：{}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Ok(_) => Ok(RemoteClone { dir }),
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
    focus: Option<String>,
    url: Option<String>,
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
        focus: None,
        url: None,
    };

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--format" | "--output" | "-o" | "--fail-on" | "--exclude" | "--ignore-rule"
            | "--config" | "--baseline" | "--compare" | "--focus" | "--url" => {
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
                    "--focus" => parsed.focus = Some(val),
                    "--url" => parsed.url = Some(val),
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
            s if s.starts_with("--focus=") => {
                parsed.focus = Some(s["--focus=".len()..].to_string())
            }
            s if s.starts_with("--url=") => parsed.url = Some(s["--url=".len()..].to_string()),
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

    // The scan target: a local path, or `--url` / `github:owner/repo`.
    let spec = match parsed.url.clone().or_else(|| parsed.path.clone()) {
        Some(p) => p,
        None => {
            let _ = writeln!(err, "error: scan requires a path or --url argument");
            let _ = write!(err, "{HELP}");
            return EXIT_USAGE;
        }
    };
    if parsed.url.is_some() && parsed.path.is_some() {
        let _ = writeln!(err, "error: give either a path or --url, not both");
        return EXIT_USAGE;
    }

    let focus = match &parsed.focus {
        Some(v) => match crate::models::Focus::from_string(v) {
            Some(f) => f,
            None => {
                let _ = writeln!(
                    err,
                    "error: unknown --focus value {v:?}; expected security|quality|all"
                );
                return EXIT_USAGE;
            }
        },
        // `scan` keeps reporting everything: CI behaviour must not change.
        None => crate::models::Focus::All,
    };

    // Remote repo: shallow-clone into a temp dir that cleans itself up.
    let remote = if is_remote_spec(&spec) {
        match clone_remote(&spec) {
            Ok(c) => Some(c),
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                return EXIT_USAGE;
            }
        }
    } else {
        None
    };
    let path = match &remote {
        Some(c) => c.dir.display().to_string(),
        None => spec.clone(),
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
        focus,
    };

    let mut result = match scan_path(target, &opts) {
        Ok(r) => r,
        Err(msg) => {
            let _ = writeln!(err, "error: {msg}");
            return EXIT_USAGE;
        }
    };
    // Show the original URL, not the throw-away clone directory.
    if let Some(r) = &remote {
        result.target = spec.clone();
        let prefix = r.dir.display().to_string();
        for skill in &mut result.skills {
            if skill.skill_path.starts_with(&prefix) {
                let rel = skill.skill_path[prefix.len()..]
                    .trim_start_matches(['\\', '/'])
                    .replace('\\', "/");
                skill.skill_path = if rel.is_empty() {
                    spec.clone()
                } else {
                    format!("{spec}/{rel}")
                };
            }
        }
    }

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
    let mut focus: crate::models::Focus = crate::models::Focus::Security;

    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--output" | "-o" | "--compare" | "--focus" | "--url" => {
                i += 1;
                if i >= args.len() {
                    let _ = writeln!(err, "error: {a} needs a value");
                    return EXIT_USAGE;
                }
                let val = args[i].clone();
                match a {
                    "--output" | "-o" => output = Some(val),
                    "--compare" => compare = Some(val),
                    "--url" => path = Some(val),
                    "--focus" => match crate::models::Focus::from_string(&val) {
                        Some(f) => focus = f,
                        None => {
                            let _ = writeln!(
                                err,
                                "error: unknown --focus value {val:?}; expected security|quality|all"
                            );
                            return EXIT_USAGE;
                        }
                    },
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
            s if s.starts_with("--url=") => path = Some(s["--url=".len()..].to_string()),
            s if s.starts_with("--focus=") => {
                match crate::models::Focus::from_string(&s["--focus=".len()..]) {
                    Some(f) => focus = f,
                    None => {
                        let _ = writeln!(
                            err,
                            "error: unknown --focus value {:?}; expected security|quality|all",
                            &s["--focus=".len()..]
                        );
                        return EXIT_USAGE;
                    }
                }
            }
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
            let _ = writeln!(err, "error: report requires a path or url argument");
            return EXIT_USAGE;
        }
    };

    match write_html_report(&path, output.as_deref(), compare.as_deref(), focus) {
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

/// Scan `spec` (local path or remote git URL), render HTML (optionally
/// diffing `compare`), write it next to the target (or to `output`), and
/// return the file path. Remote scans drop the report in the current
/// directory — the clone itself is thrown away.
fn write_html_report(
    spec: &str,
    output: Option<&str>,
    compare: Option<&str>,
    focus: crate::models::Focus,
) -> Result<std::path::PathBuf, String> {
    let remote = if is_remote_spec(spec) {
        Some(clone_remote(spec)?)
    } else {
        None
    };
    let target_str = match &remote {
        Some(c) => c.dir.display().to_string(),
        None => spec.to_string(),
    };
    let target = Path::new(&target_str);
    let opts = crate::scanner::ScanOptions {
        focus,
        ..Default::default()
    };
    let mut result = scan_path(target, &opts)?;
    if let Some(r) = &remote {
        result.target = spec.to_string();
        let prefix = r.dir.display().to_string();
        for skill in &mut result.skills {
            if skill.skill_path.starts_with(&prefix) {
                let rel = skill.skill_path[prefix.len()..]
                    .trim_start_matches(['\\', '/'])
                    .replace('\\', "/");
                skill.skill_path = if rel.is_empty() {
                    spec.to_string()
                } else {
                    format!("{spec}/{rel}")
                };
            }
        }
    }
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
            if remote.is_some() {
                std::env::current_dir()
                    .unwrap_or_else(|_| std::path::PathBuf::from("."))
                    .join("skillguard-report.html")
            } else {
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

/// Double-click entry: the branded TUI — prompt for a target, scan it with a
/// spinner, show the traffic-light verdict card, open the HTML report.
///
/// Automation hooks (used by tests, undocumented):
/// `SKILLGUARD_SCAN_DIR` pre-answers the prompt, `SKILLGUARD_NO_OPEN` skips
/// the browser, `SKILLGUARD_NO_WAIT` skips the final pause. With a preset
/// the UI degrades to plain lines so output stays parseable.
pub fn run_interactive(out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let preset = std::env::var("SKILLGUARD_SCAN_DIR").ok();
    let no_wait = std::env::var("SKILLGUARD_NO_WAIT").is_ok();
    let quiet_ui = preset.is_some();

    if !quiet_ui {
        crate::tui::init(out);
        let _ = write!(out, "{}", crate::tui::banner(VERSION));
        let _ = writeln!(out);
        let _ = write!(out, "{}", crate::tui::prompt_card());
        let _ = writeln!(out);
        let _ = write!(
            out,
            "{}",
            crate::tui::line(&format!("  {BOLD}{C_CYAN}>{RESET} "))
        );
    } else {
        let _ = writeln!(out, "skillguard {VERSION} — Agent Skill 安全审计");
    }

    let target = match preset {
        Some(d) => d,
        None => {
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

    let remote_input = is_remote_spec(&target);
    let target_path = Path::new(&target);
    if !remote_input && !target_path.exists() {
        let _ = write!(
            out,
            "{}",
            crate::tui::line(&format!("  {C_RED}✗ 路径不存在：{target}{RESET}"))
        );
        if !no_wait {
            wait_for_enter(out);
        }
        return EXIT_USAGE;
    }

    // Spinner thread beside the synchronous scan (real UI only).
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let spinner = if quiet_ui {
        let _ = writeln!(out, "正在扫描 {target} …");
        None
    } else {
        let stop2 = stop.clone();
        let tgt = target.clone();
        Some(std::thread::spawn(move || {
            use std::io::Write as _;
            use std::sync::atomic::Ordering;
            let mut i = 0usize;
            while !stop2.load(Ordering::SeqCst) {
                let frame = crate::tui::scanning(i, &tgt);
                let mut so = std::io::stdout();
                let _ = write!(so, "\r{}\x1b[0K", frame.trim_end_matches('\n'));
                let _ = so.flush();
                i += 1;
                std::thread::sleep(std::time::Duration::from_millis(90));
            }
            let mut so = std::io::stdout();
            let _ = write!(so, "\r\x1b[0K");
            let _ = so.flush();
        }))
    };

    let scanned = write_html_report(&target, None, None, crate::models::Focus::Security);

    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    if let Some(h) = spinner {
        let _ = h.join();
    }

    match scanned {
        Ok(report_path) => {
            if !quiet_ui {
                let html = std::fs::read_to_string(&report_path).unwrap_or_default();
                let (headline, red, green) = verdict_of(&html);
                let (score, grade) = score_of(&html);
                let _ = writeln!(out);
                let _ = write!(
                    out,
                    "{}",
                    crate::tui::result_card(&headline, score, &grade, red, green)
                );
                let _ = writeln!(out);
                let _ = write!(
                    out,
                    "{}",
                    crate::tui::line(&format!(
                        "  {C_GREEN}✓{RESET} HTML 报告已生成，正在默认浏览器中打开"
                    ))
                );
                let _ = write!(
                    out,
                    "{}",
                    crate::tui::line(&format!("  {DIM}{}{RESET}", report_path.display()))
                );
                if std::env::var("SKILLGUARD_NO_OPEN").is_err() {
                    open_in_browser(&report_path);
                }
                let _ = writeln!(out);
                let _ = write!(out, "{}", crate::tui::footer_wait());
            } else {
                let _ = writeln!(out, "报告已生成：{}", report_path.display());
                if std::env::var("SKILLGUARD_NO_OPEN").is_err() {
                    let _ = writeln!(out, "正在默认浏览器中打开…");
                    open_in_browser(&report_path);
                }
            }
            if !no_wait {
                wait_for_enter(out);
            }
            EXIT_OK
        }
        Err(e) => {
            if !quiet_ui {
                let _ = write!(
                    out,
                    "{}",
                    crate::tui::line(&format!("  {C_RED}✗ 扫描失败：{e}{RESET}"))
                );
            } else {
                let _ = writeln!(err, "error: {e}");
            }
            if !no_wait {
                wait_for_enter(out);
            }
            EXIT_USAGE
        }
    }
}

/// Extract the verdict headline from the generated HTML banner.
fn verdict_of(html: &str) -> (String, bool, bool) {
    let red = html.contains("verdict-bad");
    let green = html.contains("verdict-good");
    let headline = html
        .split("class=\"verdict ")
        .nth(1)
        .and_then(|s| s.split('>').nth(1))
        .and_then(|s| s.split("</div>").next())
        .map(|s| {
            s.replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
                .replace("&#39;", "'")
                .replace("&quot;", "\"")
        })
        .unwrap_or_else(|| "扫描完成".to_string());
    (headline, red, green)
}

/// Extract worst score + grade from the HTML score ring.
fn score_of(html: &str) -> (i32, String) {
    let score = html
        .split("class=\"score-num\"")
        .nth(1)
        .and_then(|s| s.split('>').nth(1))
        .and_then(|s| s.split('<').next())
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0);
    let grade = html
        .split("class=\"grade-letter\"")
        .nth(1)
        .and_then(|s| s.split('>').nth(1))
        .and_then(|s| s.split('<').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "-".to_string());
    (score, grade)
}

// ---------------------------------------------------------------------------
// `trust` / `check` — install-time fingerprints, later change detection
// ---------------------------------------------------------------------------

/// Security fingerprints of one skill's findings (sorted, deduplicated).
fn sec_fps(findings: &[crate::models::Finding]) -> Vec<String> {
    use crate::models::Category;
    let mut v: Vec<String> = findings
        .iter()
        .filter(|f| f.category == Category::Security)
        .map(crate::baseline::fingerprint)
        .collect();
    v.sort();
    v.dedup();
    v
}

fn cmd_trust(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut path: Option<String> = None;
    for a in args {
        match a.as_str() {
            "--help" | "-h" => {
                let _ = write!(out, "{HELP}");
                return EXIT_OK;
            }
            s if s.starts_with('-') => {
                let _ = writeln!(err, "error: unknown option {s:?}");
                return EXIT_USAGE;
            }
            _ => {
                if path.is_some() {
                    let _ = writeln!(err, "error: unexpected argument {a:?}");
                    return EXIT_USAGE;
                }
                path = Some(a.clone());
            }
        }
    }
    let path = match path {
        Some(p) => p,
        None => {
            let _ = writeln!(
                err,
                "error: trust requires a path (the skill you just installed)"
            );
            return EXIT_USAGE;
        }
    };
    if is_remote_spec(&path) {
        let _ = writeln!(
            err,
            "error: trust 记录的是本地技能。请先把技能下载到本地，再 skillguard trust <本地路径>"
        );
        return EXIT_USAGE;
    }
    let target = Path::new(&path);
    if !target.exists() {
        let _ = writeln!(err, "error: 路径不存在：{path}");
        return EXIT_USAGE;
    }

    let opts = crate::scanner::ScanOptions {
        focus: crate::models::Focus::Security,
        ..Default::default()
    };
    let result = match scan_path(target, &opts) {
        Ok(r) => r,
        Err(msg) => {
            let _ = writeln!(err, "error: {msg}");
            return EXIT_USAGE;
        }
    };
    if result.skills.is_empty() {
        let _ = writeln!(err, "error: 该路径下没有发现技能，无法记录信任");
        return EXIT_USAGE;
    }

    let store = crate::trust::store_path();
    let mut entries = crate::trust::load(&store).unwrap_or_default();
    let now = crate::trust::now();
    let mut saved = 0usize;
    for skill in &result.skills {
        let entry = crate::trust::TrustEntry {
            path: skill.skill_path.clone(),
            name: skill.skill_name.clone(),
            content_hash: crate::trust::content_hash(Path::new(&skill.skill_path)),
            sec_fingerprints: sec_fps(&skill.findings),
            trusted_at: now,
        };
        match entries.iter_mut().find(|e| e.path == entry.path) {
            Some(slot) => *slot = entry,
            None => entries.push(entry),
        }
        saved += 1;
    }
    if let Err(e) = crate::trust::save(&store, &entries) {
        let _ = writeln!(err, "error: {e}");
        return EXIT_USAGE;
    }

    let _ = writeln!(
        out,
        "已信任 {saved} 个技能（指纹记录于 {}）：",
        store.display()
    );
    for skill in &result.skills {
        let n = sec_fps(&skill.findings).len();
        let _ = writeln!(
            out,
            "  \u{2705} {}  （记录了 {n} 条安全基线指纹） — {}",
            skill.skill_name, skill.skill_path
        );
    }
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "今后随手运行 skillguard check，即可体检这些技能是否被改动。"
    );
    EXIT_OK
}

fn cmd_check(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut path: Option<String> = None;
    for a in args {
        match a.as_str() {
            "--help" | "-h" => {
                let _ = write!(out, "{HELP}");
                return EXIT_OK;
            }
            s if s.starts_with('-') => {
                let _ = writeln!(err, "error: unknown option {s:?}");
                return EXIT_USAGE;
            }
            _ => {
                if path.is_some() {
                    let _ = writeln!(err, "error: unexpected argument {a:?}");
                    return EXIT_USAGE;
                }
                path = Some(a.clone());
            }
        }
    }

    let store = crate::trust::store_path();
    let mut entries = crate::trust::load(&store).unwrap_or_default();
    if entries.is_empty() {
        let _ = writeln!(
            out,
            "信任库还是空的。先用 skillguard trust <路径> 记录一个技能。"
        );
        return EXIT_OK;
    }
    if let Some(p) = &path {
        let canonical = std::fs::canonicalize(p)
            .map(|c| c.display().to_string())
            .unwrap_or_else(|_| p.clone());
        entries.retain(|e| e.path == *p || e.path == canonical);
        if entries.is_empty() {
            let _ = writeln!(err, "error: {p} 不在信任库里。先运行 skillguard trust {p}");
            return EXIT_USAGE;
        }
    }

    let opts = crate::scanner::ScanOptions {
        focus: crate::models::Focus::Security,
        ..Default::default()
    };
    let mut any_red = false;
    let _ = writeln!(out, "体检 {} 个已信任技能：", entries.len());
    for entry in &entries {
        match crate::trust::check(entry, &opts) {
            crate::trust::CheckStatus::Unchanged => {
                let _ = writeln!(out, "  \u{2705} {}  未变动", entry.name);
            }
            crate::trust::CheckStatus::ChangedNoNewRisks => {
                let _ = writeln!(
                    out,
                    "  \u{1f7e1} {}  内容有变动，但没有出现新的安全风险",
                    entry.name
                );
            }
            crate::trust::CheckStatus::ChangedWithNewRisks { new } => {
                any_red = true;
                let _ = writeln!(
                    out,
                    "  \u{1f534} {}  被改动过，出现了 {} 条以前没有的安全告警：",
                    entry.name,
                    new.len()
                );
                for f in &new {
                    let _ = writeln!(
                        out,
                        "       · {} （{}，{}）",
                        crate::plain::explain(&f.rule_id, f.category),
                        f.rule_id,
                        f.file
                    );
                }
            }
            crate::trust::CheckStatus::Missing => {
                let _ = writeln!(
                    out,
                    "  \u{26a0}\u{fe0f} {}  路径不存在了（记录于 {}）",
                    entry.name,
                    crate::trust::date_str(entry.trusted_at)
                );
            }
        }
    }
    if any_red {
        let _ = writeln!(out);
        let _ = writeln!(out, "建议：出现新告警的技能先别用，确认改动来源后再决定。");
        EXIT_FINDINGS
    } else {
        EXIT_OK
    }
}
