//! Credential / secret leakage rules (SEC001-SEC002).

use regex::Regex;

use super::base::{finding, iter_matches, redact, RuleDef, ScanContext};
use crate::models::{Category, Finding, Severity};

use std::cell::RefCell;
use std::collections::HashMap;

struct SecretPattern {
    label: &'static str,
    severity: Severity,
    description: &'static str,
    pattern: &'static str,
}

const SECRET_PATTERNS: &[SecretPattern] = &[
    SecretPattern {
        label: "AWS Access Key",
        severity: Severity::Critical,
        description: "hard-coded AWS access key id",
        pattern: r"\b(?:AKIA|ASIA|ABIA|ACCA)[0-9A-Z]{16}\b",
    },
    SecretPattern {
        label: "AWS Secret Key",
        severity: Severity::Critical,
        description: "hard-coded AWS secret access key",
        pattern: r#"(?i)aws_secret_access_key\s*[:=]\s*['\"]?([A-Za-z0-9/+=]{30,})['\"]?"#,
    },
    SecretPattern {
        label: "GitHub Token",
        severity: Severity::Critical,
        description: "hard-coded GitHub token",
        pattern: r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36,}\b",
    },
    SecretPattern {
        label: "GitHub PAT",
        severity: Severity::Critical,
        description: "hard-coded GitHub personal access token (fine-grained)",
        pattern: r"\bgithub_pat_[A-Za-z0-9_]{22,}\b",
    },
    SecretPattern {
        label: "Slack Token",
        severity: Severity::Critical,
        description: "hard-coded Slack token",
        pattern: r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b",
    },
    SecretPattern {
        label: "OpenAI-style Key",
        severity: Severity::Critical,
        description: "hard-coded OpenAI-compatible API key",
        pattern: r"\bsk-[A-Za-z0-9_-]{20,}\b",
    },
    SecretPattern {
        label: "Anthropic Key",
        severity: Severity::Critical,
        description: "hard-coded Anthropic API key",
        pattern: r"\bsk-ant-[A-Za-z0-9_-]{20,}\b",
    },
    SecretPattern {
        label: "Stripe Key",
        severity: Severity::Critical,
        description: "hard-coded Stripe secret key",
        pattern: r"\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{20,}\b",
    },
    SecretPattern {
        label: "Private Key Block",
        severity: Severity::Critical,
        description: "private key material embedded in the skill",
        pattern: r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----",
    },
    SecretPattern {
        label: "JWT",
        severity: Severity::High,
        description: "hard-coded JWT",
        pattern: r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b",
    },
    SecretPattern {
        label: "Database URL",
        severity: Severity::Critical,
        description: "database connection string with embedded credentials",
        pattern: r#"\b(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis|rediss|amqp)://[^\s:'\"/]+:[^\s@'\"/]+@"#,
    },
    SecretPattern {
        label: "Generic Password",
        severity: Severity::High,
        description: "hard-coded password / secret assignment",
        pattern: r#"(?i)\b(?:password|passwd|pwd|secret|token|api[_-]?key|access[_-]?key)\s*[:=]\s*['\"][^'\"\s]{6,}['\"]"#,
    },
    SecretPattern {
        label: "Bearer Token",
        severity: Severity::High,
        description: "hard-coded bearer token",
        pattern: r"(?i)\bbearer\s+[A-Za-z0-9._\-]{20,}",
    },
    SecretPattern {
        label: "Basic Auth Header",
        severity: Severity::High,
        description: "hard-coded HTTP basic credentials",
        pattern: r#"(?i)\bauthorization\s*[:=]\s*['\"]?basic\s+[A-Za-z0-9+/=]{12,}"#,
    },
];

const PLACEHOLDER_RE: &str = r"(?i)(?:example|sample|dummy|placeholder|your[_-]?|xxx+|<[^>]+>|\{\{.*\}\}|\$\{.*\}|changeme|redacted|fake|test[_-]?key|0{8,}|a{8,}|must[-_]?not[-_]?leak|not[-_]?a[-_]?secret|your[_-]?key|insert[_-]?|(?:secret|token|key|password|passwd)[-_]?\d{4,}|\d{6,}$)";
const TEST_PATH_RE: &str = r"(?i)(?:^|/)(?:tests?|__tests__|fixtures?|mocks?|samples?|examples?|testdata)(?:/|$)|(?:^|/)test_[^/]+$|(?:^|/)[^/]+\.(?:test|spec)\.[^/]+$|(?:^|/)[^/]+_test\.[^/]+$";
const ENV_NAME_RE: &str = r"(^|/)(\.env|.*\.env\.(local|prod|production|development|dev))$";

const SEC001_REM: &str = "Remove the secret, revoke it at the provider, and reference an environment variable (e.g. os.environ['MY_TOKEN']) instead.";
const SEC002_REM: &str =
    "Delete the .env file, rotate any leaked secrets, and add .env to .gitignore.";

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

/// Reduce the chance of copying a secret out of a report line.
fn scrub(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut s: String = if chars.len() > 160 {
        let mut t: String = chars.iter().take(160).collect();
        t.push('\u{2026}');
        t
    } else {
        line.to_string()
    };
    s = s.trim().to_string();
    s
}

fn check_sec001(ctx: &ScanContext) -> Vec<Finding> {
    let mut out = Vec::new();
    let placeholder = cached(PLACEHOLDER_RE);
    let test_path = cached(TEST_PATH_RE);
    for src in &ctx.files {
        let norm = src.rel_path.replace('\\', "/");
        let in_test_path = test_path.is_match(&norm);
        for sp in SECRET_PATTERNS {
            let pattern = cached(sp.pattern);
            for hit in iter_matches(&pattern, &src.text) {
                if placeholder.is_match(&hit.whole) {
                    continue;
                }
                let mut effective = sp.severity;
                if in_test_path && sp.label == "Generic Password" {
                    effective = Severity::Low;
                }
                out.push(
                    finding(
                        "SEC001",
                        Category::Security,
                        effective,
                        SEC001_REM,
                        format!(
                            "{} ({}): value looks live; redacted={}",
                            sp.description,
                            sp.label,
                            redact(&hit.whole, 4)
                        ),
                        src.rel_path.clone(),
                    )
                    .line(hit.line_no)
                    .snippet(scrub(&hit.line)),
                );
            }
        }
    }
    out
}

fn check_sec002(ctx: &ScanContext) -> Vec<Finding> {
    let name_re = cached(ENV_NAME_RE);
    let mut out = Vec::new();
    for src in &ctx.files {
        let norm = src.rel_path.replace('\\', "/");
        if name_re.is_match(&norm) {
            out.push(finding(
                "SEC002",
                Category::Security,
                Severity::High,
                SEC002_REM,
                "environment file is shipped inside the skill package",
                src.rel_path.clone(),
            ));
        }
    }
    out
}

pub fn rules() -> Vec<RuleDef> {
    vec![
        RuleDef {
            id: "SEC001",
            title: "No hard-coded credentials",
            category: Category::Security,
            severity: Severity::Critical,
            description: "A large-scale 2026 study of public agent-skill registries found credential leakage in roughly 3% of published skills. Secrets must never ship inside a skill.",
            remediation: SEC001_REM,
            check: check_sec001,
        },
        RuleDef {
            id: "SEC002",
            title: "No committed .env files",
            category: Category::Security,
            severity: Severity::High,
            description: "Committed .env files almost always carry real credentials.",
            remediation: SEC002_REM,
            check: check_sec002,
        },
    ]
}
