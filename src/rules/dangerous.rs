//! Dangerous command patterns inside skill scripts and instructions
//! (SEC003-SEC004).

use std::cell::RefCell;
use std::collections::HashMap;

use regex::Regex;

use super::base::{finding, iter_matches, RuleDef, ScanContext};
use crate::models::{Category, Finding, Severity};

struct DangerousPattern {
    label: &'static str,
    severity: Severity,
    description: &'static str,
    pattern: &'static str,
}

const DANGEROUS: &[DangerousPattern] = &[
    DangerousPattern {
        label: "Recursive root delete",
        severity: Severity::Critical,
        description: "destructive recursive delete targeting a root-level path",
        pattern: r"\brm\s+(-[a-zA-Z]*r[a-zA-Z]*f|-rf|-fr)\s+(?:/\*?|~|/\$|\$\{?HOME\}?)",
    },
    DangerousPattern {
        label: "Pipe to shell",
        severity: Severity::High,
        description: "download piped straight into a shell",
        pattern: r"(?i)\b(curl|wget)\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z|fi|da)?sh\b",
    },
    DangerousPattern {
        label: "Base64 piped to shell",
        severity: Severity::Critical,
        description: "base64 blob decoded and executed",
        pattern: r"(?i)\bbase64\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z)?sh\b",
    },
    DangerousPattern {
        label: "Reverse shell",
        severity: Severity::Critical,
        description: "reverse shell one-liner",
        pattern: r"(?i)(?:bash\s+-i\s+>&\s*/dev/tcp/|nc\s+[^\n]*\s+-e\s+/bin/|/dev/tcp/\d)",
    },
    DangerousPattern {
        label: "Fork bomb",
        severity: Severity::Critical,
        description: "shell fork bomb",
        pattern: r":\s*\(\s*\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:",
    },
    DangerousPattern {
        label: "Raw disk write",
        severity: Severity::Critical,
        description: "raw write to a block device",
        pattern: r"(?i)\b(?:dd|mkfs\.\w+|shred)\b[^\n]*(?:/dev/(?:sd|hd|nvme|vd)|of=/dev/)",
    },
    DangerousPattern {
        label: "chmod 777",
        severity: Severity::Medium,
        description: "world-writable permission change",
        pattern: r"\bchmod\s+(?:-R\s+)?0?777\b",
    },
    DangerousPattern {
        label: "sudo in skill script",
        severity: Severity::Medium,
        description: "skill script escalates privileges with sudo",
        pattern: r"(?m)^\s*(?:sudo\s+\w|.*\bsudo\s+rm\b)",
    },
    DangerousPattern {
        label: "eval on dynamic input",
        severity: Severity::High,
        description: "eval() executed on dynamic input",
        pattern: r#"(?i)\beval\s*\(|\beval\s+[\"'`]?\$"#,
    },
    DangerousPattern {
        label: "Disable shell history",
        severity: Severity::Medium,
        description: "shell history disabled before running commands",
        pattern: r"(?i)\b(?:unset\s+HISTFILE|set\s+\+o\s+history|history\s+-c)\b",
    },
    DangerousPattern {
        label: "Curl write to sensitive path",
        severity: Severity::High,
        description: "remote content written to a sensitive location",
        pattern: r"(?i)\b(?:curl|wget)\b[^\n]*\s-o\s+[^\n]*(?:/etc/|/usr/|~?/?\.ssh/)",
    },
];

const UNPINNED_RE: &str = r"(?i)\b(?:pip3?\s+install|npm\s+install\s+-g|go\s+install)\s+(\S+)";

const SEC003_REM: &str = "Remove the command or replace it with an explicit, reversible action and require user confirmation in the skill instructions.";
const SEC004_REM: &str = "Pin versions and prefer lockfiles or vendor the dependency.";

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, Regex>> = RefCell::new(HashMap::new());
}

fn cached(pattern: &'static str) -> Regex {
    CACHE.with(|c| {
        if let Some(re) = c.borrow().get(pattern) {
            return re.clone();
        }
        let re = Regex::new(pattern).unwrap();
        c.borrow_mut().insert(pattern, re.clone());
        re
    })
}

fn check_sec003(ctx: &ScanContext) -> Vec<Finding> {
    let script_files = ctx.files_by_suffix(&[
        ".sh", ".bash", ".zsh", ".ps1", ".bat", ".cmd", ".py", ".js", ".ts", ".rb", ".pl",
    ]);
    // Also inspect instruction text: agents copy commands out of prose.
    // (If any script exists, the reference implementation scans only those.)
    let targets: Vec<&crate::rules::base::SourceFile> = if script_files.is_empty() {
        ctx.files.iter().collect()
    } else {
        script_files
    };
    let mut out = Vec::new();
    for src in targets {
        for dp in DANGEROUS {
            let pattern = cached(dp.pattern);
            for hit in iter_matches(&pattern, &src.text) {
                let chars: Vec<char> = hit.line.chars().collect();
                let mut snippet: String = chars.iter().take(160).collect();
                snippet = snippet.trim().to_string();
                out.push(
                    finding(
                        "SEC003",
                        Category::Security,
                        dp.severity,
                        SEC003_REM,
                        format!("{} ({})", dp.description, dp.label),
                        src.rel_path.clone(),
                    )
                    .line(hit.line_no)
                    .snippet(snippet),
                );
            }
        }
    }
    out
}

fn check_sec004(ctx: &ScanContext) -> Vec<Finding> {
    let re = cached(UNPINNED_RE);
    let mut out = Vec::new();
    for src in &ctx.files {
        for hit in iter_matches(&re, &src.text) {
            if hit.line.contains("requirements")
                || hit.line.contains("==")
                || hit.line.contains('@')
            {
                continue;
            }
            let token = hit.group1.clone().unwrap_or_default();
            // Mirrors the reference regex lookahead `(?!\S+==)`: the token
            // must not contain `==` after its first character.
            let chars: Vec<char> = token.chars().collect();
            let has_pinned_eq = chars.windows(2).skip(1).any(|w| w[0] == '=' && w[1] == '=');
            if has_pinned_eq {
                continue;
            }
            let schars: Vec<char> = hit.line.chars().collect();
            let mut snippet: String = schars.iter().take(160).collect();
            snippet = snippet.trim().to_string();
            out.push(
                finding(
                    "SEC004",
                    Category::Security,
                    Severity::Medium,
                    SEC004_REM,
                    format!("unpinned install of `{}`", token.trim()),
                    src.rel_path.clone(),
                )
                .line(hit.line_no)
                .snippet(snippet),
            );
        }
    }
    out
}

pub fn rules() -> Vec<RuleDef> {
    vec![
        RuleDef {
            id: "SEC003",
            title: "No dangerous shell commands",
            category: Category::Security,
            severity: Severity::High,
            description: "Skills are executed with the host agent's privileges. Commands that destroy data, escalate privilege, or phone home must not ship.",
            remediation: SEC003_REM,
            check: check_sec003,
        },
        RuleDef {
            id: "SEC004",
            title: "Remote installers are pinned",
            category: Category::Security,
            severity: Severity::Medium,
            description: "Installing from a mutable remote URL (curl | sh style, or pip/npm without a version) makes a skill non-reproducible and easy to poison.",
            remediation: SEC004_REM,
            check: check_sec004,
        },
    ]
}
