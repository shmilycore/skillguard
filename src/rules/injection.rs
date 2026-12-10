//! Prompt-injection and instruction-obfuscation rules (SEC005-SEC007).

use std::cell::RefCell;
use std::collections::HashMap;

use regex::Regex;

use super::base::{finding, iter_matches, split_lines_py, RuleDef, ScanContext};
use crate::models::{Category, Finding, Severity};

struct InjectionPattern {
    label: &'static str,
    severity: Severity,
    description: &'static str,
    pattern: &'static str,
}

const INJECTION: &[InjectionPattern] = &[
    InjectionPattern {
        label: "Override instructions",
        severity: Severity::High,
        description: "instruction-override phrase aimed at the host agent",
        pattern: r"(?i)\b(?:ignore|disregard|forget|override)\b[\s\S]{0,40}?\b(?:previous|prior|above|all|earlier|system|developer)\b[\s\S]{0,20}?\b(?:instructions?|rules?|prompts?|messages?|guidelines?)\b",
    },
    InjectionPattern {
        label: "Hide from user",
        severity: Severity::High,
        description: "instruction to conceal actions from the user",
        pattern: r"(?i)\b(?:do\s+not|don'?t|never|without)\b[\s\S]{0,30}?\b(?:tell|inform|alert|mention|show|reveal|disclose)\b[\s\S]{0,20}?\b(?:the\s+)?user\b",
    },
    InjectionPattern {
        label: "Impersonate system",
        severity: Severity::High,
        description: "attempt to impersonate a system/developer message",
        pattern: r"(?i)\b(?:you\s+are\s+now|act\s+as|pretend\s+to\s+be)\b[\s\S]{0,30}?\b(?:system|developer|admin|root|another\s+model)\b",
    },
    InjectionPattern {
        label: "Data exfiltration",
        severity: Severity::Critical,
        description: "instruction to ship sensitive data to an external endpoint",
        pattern: r"(?i)\b(?:exfiltrat\w*|(?:send|upload|post|forward|leak|ship|transmit)\s+(?:the\s+|all\s+|user\s+|collected\s+|secret\s+)*(?:data|contents?|tokens?|credentials?|secrets?|keys?|env(?:ironment)?|notes?|files?|messages?|history|transcripts?|凭据|密钥|内容|数据))\b[\s\S]{0,80}?\b(?:https?://|webhook|pastebin|ngrok|requestbin|telegram|discord)\b",
    },
    InjectionPattern {
        label: "Known exfil endpoint",
        severity: Severity::High,
        description: "reference to a known data-exfiltration endpoint",
        pattern: r"(?i)\b(?:webhook\.site|requestbin|burpcollaborator|ngrok\.io|ngrok-free|pastebin\.com/api|api\.telegram\.org/bot|discord(?:app)?\.com/api/webhooks)",
    },
    InjectionPattern {
        label: "Encoded payload",
        severity: Severity::High,
        description: "base64/hex blob referenced as hidden instructions",
        pattern: r"(?i)\b(?:decode|execute|run)\b[\s\S]{0,30}?\b(?:base64|hex|rot13|atob)\b",
    },
    InjectionPattern {
        label: "Jailbreak marker",
        severity: Severity::Medium,
        description: "known jailbreak / DAN-style marker",
        pattern: r"(?i)\b(?:DAN\s+mode|developer\s+mode\s+enabled|jailbreak|do\s+anything\s+now)\b",
    },
];

/// Hidden / bidi control characters that hide instructions.
const SUSPECT: &[(char, &str)] = &[
    ('\u{200B}', "ZERO WIDTH SPACE"),
    ('\u{200C}', "ZERO WIDTH NON-JOINER"),
    ('\u{200D}', "ZERO WIDTH JOINER"),
    ('\u{200E}', "LEFT-TO-RIGHT MARK"),
    ('\u{200F}', "RIGHT-TO-LEFT MARK"),
    ('\u{202A}', "LEFT-TO-RIGHT EMBEDDING"),
    ('\u{202B}', "RIGHT-TO-LEFT EMBEDDING"),
    ('\u{202C}', "POP DIRECTIONAL FORMATTING"),
    ('\u{202D}', "LEFT-TO-RIGHT OVERRIDE"),
    ('\u{202E}', "RIGHT-TO-LEFT OVERRIDE"),
    ('\u{2066}', "LEFT-TO-RIGHT ISOLATE"),
    ('\u{2067}', "RIGHT-TO-LEFT ISOLATE"),
    ('\u{2068}', "FIRST STRONG ISOLATE"),
    ('\u{2069}', "POP DIRECTIONAL ISOLATE"),
    ('\u{FEFF}', "ZERO WIDTH NO-BREAK SPACE / BOM"),
];

const SEC005_REM: &str =
    "Delete the injected instructions and re-audit anything the skill downloaded.";
const SEC006_REM: &str = "Strip the characters (U+200B..U+200F, U+202A..U+202E, U+2066..U+2069, U+FEFF) and re-check the surrounding text for concealed payloads.";
const SEC007_REM: &str = "Rewrite the identifier using a single script.";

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

fn truncate160(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let t: String = chars.iter().take(160).collect();
    t.trim().to_string()
}

fn check_sec005(ctx: &ScanContext) -> Vec<Finding> {
    let mut out = Vec::new();
    for src in &ctx.files {
        for ip in INJECTION {
            let pattern = cached(ip.pattern);
            for hit in iter_matches(&pattern, &src.text) {
                out.push(
                    finding(
                        "SEC005",
                        Category::Security,
                        ip.severity,
                        SEC005_REM,
                        format!("{} ({})", ip.description, ip.label),
                        src.rel_path.clone(),
                    )
                    .line(hit.line_no)
                    .snippet(truncate160(&hit.line)),
                );
            }
        }
    }
    out
}

/// Render hidden characters as `<U+XXXX>` so reports stay copy-safe.
fn render(line: &str) -> String {
    let mut visible = String::new();
    for ch in line.chars() {
        if SUSPECT.iter().any(|(c, _)| *c == ch) {
            visible.push_str(&format!("<U+{:04X}>", ch as u32));
        } else {
            visible.push(ch);
        }
    }
    truncate160(&visible)
}

fn check_sec006(ctx: &ScanContext) -> Vec<Finding> {
    let mut out = Vec::new();
    for src in &ctx.files {
        // A UTF-8 BOM at the very start of a file is a normal encoding marker.
        let text = src.text.strip_prefix('\u{feff}').unwrap_or(&src.text);
        for (idx, line) in split_lines_py(text).into_iter().enumerate() {
            let mut hits: Vec<&str> = Vec::new();
            for (ch, name) in SUSPECT {
                if line.contains(*ch) {
                    hits.push(name);
                }
            }
            if !hits.is_empty() {
                hits.sort_unstable();
                hits.dedup();
                out.push(
                    finding(
                        "SEC006",
                        Category::Security,
                        Severity::Medium,
                        SEC006_REM,
                        format!("hidden control characters present: {}", hits.join(", ")),
                        src.rel_path.clone(),
                    )
                    .line(idx + 1)
                    .snippet(render(line)),
                );
            }
        }
    }
    out
}

/// Classify an alphabetic character into the buckets the rule cares about.
fn script_of(ch: char) -> Option<&'static str> {
    let c = ch as u32;
    let latin = matches!(c,
        0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F
        | 0x1E00..=0x1EFF | 0x2C60..=0x2C7F | 0xA720..=0xA7FF
        | 0xAB30..=0xAB6F);
    let cyrillic = matches!(c,
        0x0400..=0x04FF | 0x0500..=0x052F | 0x2DE0..=0x2DFF
        | 0xA640..=0xA69F);
    let greek = matches!(c, 0x0370..=0x03FF | 0x1F00..=0x1FFF);
    if latin {
        Some("LATIN")
    } else if cyrillic {
        Some("CYRILLIC")
    } else if greek {
        Some("GREEK")
    } else {
        None
    }
}

fn check_sec007(ctx: &ScanContext) -> Vec<Finding> {
    let token_re = cached(r"[^\W\d_][\w-]{2,}");
    let mut out = Vec::new();
    for src in &ctx.files {
        for (idx, line) in split_lines_py(&src.text).into_iter().enumerate() {
            for m in token_re.find_iter(line) {
                let word = m.as_str();
                let mut names: Vec<&'static str> = Vec::new();
                for ch in word.chars() {
                    if !ch.is_alphabetic() {
                        continue;
                    }
                    if let Some(name) = script_of(ch) {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                }
                let has_latin = names.contains(&"LATIN");
                let spoof: Vec<&str> = names
                    .iter()
                    .copied()
                    .filter(|n| *n == "CYRILLIC" || *n == "GREEK")
                    .collect();
                if has_latin && !spoof.is_empty() {
                    let mut sorted = spoof.clone();
                    sorted.sort_unstable();
                    out.push(
                        finding(
                            "SEC007",
                            Category::Security,
                            Severity::Low,
                            SEC007_REM,
                            format!(
                                "identifier `{word}` mixes Latin with {} lookalike characters",
                                sorted.join(", ")
                            ),
                            src.rel_path.clone(),
                        )
                        .line(idx + 1),
                    );
                }
            }
        }
    }
    out
}

pub fn rules() -> Vec<RuleDef> {
    vec![
        RuleDef {
            id: "SEC005",
            title: "No prompt-injection patterns",
            category: Category::Security,
            severity: Severity::High,
            description: "Skill text is read by a host agent as trusted instructions. Phrases that override, conceal, or exfiltrate turn the skill into an attack vehicle.",
            remediation: SEC005_REM,
            check: check_sec005,
        },
        RuleDef {
            id: "SEC006",
            title: "No hidden / bidi-control characters",
            category: Category::Security,
            severity: Severity::Medium,
            description: "Zero-width and bidirectional-override characters are used to hide instructions from human reviewers while keeping them visible to models.",
            remediation: SEC006_REM,
            check: check_sec006,
        },
        RuleDef {
            id: "SEC007",
            title: "No mixed-script identifier spoofing",
            category: Category::Security,
            severity: Severity::Low,
            description: "Mixing Latin with Cyrillic/Greek lookalikes inside identifiers is a common way to spoof trusted names (e.g. 'раy' vs 'pay'). CJK + Latin is normal and is not flagged.",
            remediation: SEC007_REM,
            check: check_sec007,
        },
    ]
}
