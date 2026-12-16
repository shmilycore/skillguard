//! Shared scanning context and helpers used by every rule.

use std::collections::HashSet;
use std::path::PathBuf;

use regex::Regex;

use crate::frontmatter::Frontmatter;
use crate::models::{Category, Finding, Severity};

/// One text file collected from a skill package.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub rel_path: String,
    pub text: String,
}

impl SourceFile {
    /// File suffix including the dot, lower-cased (mirrors `Path.suffix`).
    pub fn suffix(&self) -> String {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        match name.rfind('.') {
            Some(pos) if pos > 0 => name[pos..].to_ascii_lowercase(),
            _ => String::new(),
        }
    }
}

/// Everything a rule needs to inspect one skill.
#[derive(Debug, Clone)]
pub struct ScanContext {
    pub skill_dir: PathBuf,
    pub skill_name: String,
    pub frontmatter: Frontmatter,
    pub body: String,
    pub skill_md: SourceFile,
    pub files: Vec<SourceFile>,
    pub parse_warnings: Vec<String>,
}

impl ScanContext {
    pub fn files_by_suffix(&self, suffixes: &[&str]) -> Vec<&SourceFile> {
        let wanted: HashSet<String> = suffixes.iter().map(|s| s.to_ascii_lowercase()).collect();
        self.files
            .iter()
            .filter(|f| wanted.contains(&f.suffix()))
            .collect()
    }
}

/// Metadata + check function for one built-in rule.
#[derive(Clone, Copy)]
pub struct RuleDef {
    pub id: &'static str,
    pub title: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub description: &'static str,
    pub remediation: &'static str,
    pub check: fn(&ScanContext) -> Vec<Finding>,
}

/// Build a finding with this rule's default metadata; chain `.line()` /
/// `.snippet()` / `.severity()` to override.
pub fn finding(
    id: &str,
    category: Category,
    severity: Severity,
    remediation: &str,
    message: impl Into<String>,
    file: impl Into<String>,
) -> Finding {
    Finding {
        rule_id: id.to_string(),
        severity,
        category,
        message: message.into(),
        file: file.into(),
        line: None,
        snippet: None,
        remediation: Some(remediation.to_string()),
        baselined: false,
    }
}

/// One regex hit inside a file (mirrors `iter_matches` in the reference).
pub struct Hit {
    pub line_no: usize,
    pub line: String,
    pub whole: String,
    pub group1: Option<String>,
}

/// Split text the way `str.splitlines()` does in Python (also splits on
/// `\x0b`, `\x0c`, `\x1c`-`\x1e`, U+0085, U+2028/9).
///
/// Line terminators are matched as **UTF-8 byte sequences**, never as bare
/// bytes >= 0x80: U+0085 (NEL) is `C2 85`, and a raw `0x85` byte is almost
/// always a multi-byte character's continuation (e.g. ✅ U+2705 = `E2 9C 85`)
/// — slicing there would panic on a non-char-boundary.
pub fn split_lines_py(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let b = bytes[i];
        let sep_len = if b == b'\r' {
            if i + 1 < len && bytes[i + 1] == b'\n' {
                2
            } else {
                1
            }
        } else if b == b'\n' || b == 0x0b || b == 0x0c || b == 0x1c || b == 0x1d || b == 0x1e {
            1
        } else {
            0
        };
        if sep_len > 0 {
            lines.push(&text[start..i]);
            i += sep_len;
            start = i;
            continue;
        }
        // U+0085 NEL (UTF-8: C2 85).
        if b == 0xC2 && i + 1 < len && bytes[i + 1] == 0x85 {
            lines.push(&text[start..i]);
            i += 2;
            start = i;
            continue;
        }
        // U+2028 / U+2029 (multi-byte in UTF-8: E2 80 A8 / E2 80 A9)
        if b == 0xE2
            && i + 2 < len
            && bytes[i + 1] == 0x80
            && (bytes[i + 2] == 0xA8 || bytes[i + 2] == 0xA9)
        {
            lines.push(&text[start..i]);
            i += 3;
            start = i;
            continue;
        }
        i += 1;
    }
    if start < len {
        lines.push(&text[start..]);
    }
    lines
}

/// Yield every regex hit in text, line by line.
pub fn iter_matches(re: &Regex, text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (idx, line) in split_lines_py(text).into_iter().enumerate() {
        for caps in re.captures_iter(line) {
            let whole = caps
                .get(0)
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            let group1 = caps.get(1).map(|m| m.as_str().to_string());
            hits.push(Hit {
                line_no: idx + 1,
                line: line.to_string(),
                whole,
                group1,
            });
        }
    }
    hits
}

/// Redact a secret-looking string for safe display in reports.
///
/// Prefers the actual secret payload (the last quoted string, or the text
/// after `=`/`:`) so key names are not masked by mistake.
pub fn redact(value: &str, keep: usize) -> String {
    let quoted = Regex::new(r#"[\"']([^\"']+)[\"']"#).unwrap();
    let assigned = Regex::new(r"[:=]\s*(\S+)").unwrap();
    let mut payload = value.to_string();
    if let Some(caps) = quoted.captures(value) {
        payload = caps.get(1).unwrap().as_str().to_string();
    } else if let Some(caps) = assigned.captures(value) {
        payload = caps
            .get(1)
            .unwrap()
            .as_str()
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
    }
    let chars: Vec<char> = payload.chars().collect();
    let n = chars.len();
    if n <= keep * 2 {
        let head: String = chars.iter().take(1).collect();
        let stars = std::cmp::max(n.saturating_sub(1), 1);
        return format!("{}{}", head, "*".repeat(stars));
    }
    let head: String = chars.iter().take(keep).collect();
    let tail: String = chars.iter().skip(n - keep).collect();
    format!("{}{}{}", head, "*".repeat(n - keep * 2), tail)
}
