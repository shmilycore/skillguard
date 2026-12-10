//! Baseline files: fingerprint existing findings so CI only fails on *new* ones.
//!
//! Fingerprint input is `rule_id \\0 file \\0 message \\0 snippet` — deliberately
//! **without the line number**, so inserting lines above a finding does not
//! invalidate the baseline. The 64-bit FNV-1a hash of that tuple is what gets
//! stored; duplicates are counted as a multiset.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::models::Finding;

/// One baselined finding.
#[derive(Debug, Clone)]
pub struct BaselineEntry {
    pub hash: String,
    pub rule_id: String,
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct Baseline {
    /// hash -> how many occurrences were recorded.
    counts: HashMap<String, usize>,
    pub entries: Vec<BaselineEntry>,
}

fn fnv1a64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Stable fingerprint of one finding.
pub fn fingerprint(f: &Finding) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(f.rule_id.as_bytes());
    buf.push(0);
    buf.extend_from_slice(f.file.as_bytes());
    buf.push(0);
    buf.extend_from_slice(f.message.as_bytes());
    buf.push(0);
    buf.extend_from_slice(f.snippet.as_deref().unwrap_or("").as_bytes());
    format!("{:016x}", fnv1a64(&buf))
}

impl Baseline {
    /// Mark every finding whose fingerprint is in the baseline. Matching is
    /// a multiset: the Nth duplicate of a fingerprint consumes one baseline slot.
    pub fn mark(&self, findings: &mut [Finding]) {
        let mut used: HashMap<String, usize> = HashMap::new();
        for f in findings.iter_mut() {
            let hash = fingerprint(f);
            let seen = used.entry(hash.clone()).or_insert(0);
            let hit = self
                .counts
                .get(&hash)
                .map(|max| *seen < *max)
                .unwrap_or(false);
            if hit {
                *seen += 1;
                f.baselined = true;
            } else {
                f.baselined = false;
            }
        }
    }

    pub fn contains_hash(&self, hash: &str) -> bool {
        self.counts.contains_key(hash)
    }
}

/// Build a baseline from the current findings (used by `--update-baseline`).
pub fn from_findings(findings: &[Finding]) -> Baseline {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut entries: Vec<BaselineEntry> = Vec::new();
    for f in findings {
        let hash = fingerprint(f);
        *counts.entry(hash.clone()).or_insert(0) += 1;
        entries.push(BaselineEntry {
            hash,
            rule_id: f.rule_id.clone(),
            file: f.file.clone(),
            message: f.message.clone(),
        });
    }
    // Deterministic order: rule_id, file, message, then hash.
    entries.sort_by(|a, b| {
        (&a.rule_id, &a.file, &a.message, &a.hash).cmp(&(&b.rule_id, &b.file, &b.message, &b.hash))
    });
    Baseline { counts, entries }
}

/// Serialize deterministically (stable key order, 2-space indent, no
/// timestamps — same input, same bytes).
pub fn to_json(baseline: &Baseline) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"tool\": \"skillguard\",\n");
    out.push_str("  \"kind\": \"baseline\",\n");
    out.push_str(&format!("  \"count\": {},\n", baseline.entries.len()));
    out.push_str("  \"findings\": ");
    if baseline.entries.is_empty() {
        out.push_str("[]\n}");
        return out;
    }
    out.push_str("[\n");
    for (i, e) in baseline.entries.iter().enumerate() {
        out.push_str("    {\n");
        out.push_str(&format!("      \"hash\": \"{}\",\n", e.hash));
        out.push_str(&format!("      \"rule_id\": {},\n", json_str(&e.rule_id)));
        out.push_str(&format!("      \"file\": {},\n", json_str(&e.file)));
        out.push_str(&format!("      \"message\": {}\n", json_str(&e.message)));
        if i + 1 < baseline.entries.len() {
            out.push_str("    },\n");
        } else {
            out.push_str("    }\n");
        }
    }
    out.push_str("  ]\n}");
    out
}

fn json_str(s: &str) -> String {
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

pub fn write(path: &Path, baseline: &Baseline) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    fs::write(path, to_json(baseline)).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Parse a baseline file (JSON). Tolerant of extra fields; requires
/// `findings[].hash` (or `findings[].fingerprint` as an alias).
pub fn load(path: &Path) -> Result<Baseline, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    parse(&text, path)
}

pub fn parse(text: &str, path: &Path) -> Result<Baseline, String> {
    parse_json(text, path)
}

// --- minimal JSON reader for the baseline schema ---------------------------

fn parse_json(text: &str, path: &Path) -> Result<Baseline, String> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    skip_ws(bytes, &mut i);
    let obj = parse_object(bytes, &mut i)?;

    let findings = obj
        .iter()
        .find(|(k, _)| k == "findings")
        .map(|(_, v)| v.clone());
    let arr = match findings {
        Some(Json::Array(a)) => a,
        Some(_) => return Err("findings must be an array".to_string()),
        None => return Err(format!("{}: missing `findings` array", path.display())),
    };

    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut entries = Vec::new();
    for item in &arr {
        let fields = match item {
            Json::Object(o) => o,
            _ => return Err("each finding must be an object".to_string()),
        };
        let get = |key: &str| -> Option<String> {
            fields
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| match v {
                    Json::Str(s) => Some(s.clone()),
                    _ => None,
                })
        };
        let hash = get("hash")
            .or_else(|| get("fingerprint"))
            .ok_or("finding missing `hash`")?;
        let rule_id = get("rule_id").unwrap_or_default();
        let file = get("file").unwrap_or_default();
        let message = get("message").unwrap_or_default();
        *counts.entry(hash.clone()).or_insert(0) += 1;
        entries.push(BaselineEntry {
            hash,
            rule_id,
            file,
            message,
        });
    }
    entries.sort_by(|a, b| {
        (&a.rule_id, &a.file, &a.message, &a.hash).cmp(&(&b.rule_id, &b.file, &b.message, &b.hash))
    });
    let _ = path;
    Ok(Baseline { counts, entries })
}

#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
    Other,
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
        *i += 1;
    }
}

fn parse_value(b: &[u8], i: &mut usize) -> Result<Json, String> {
    skip_ws(b, i);
    match b.get(*i) {
        Some(b'"') => parse_string(b, i).map(Json::Str),
        Some(b'[') => {
            *i += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    return Ok(Json::Array(items));
                }
                items.push(parse_value(b, i)?);
                skip_ws(b, i);
                match b.get(*i) {
                    Some(b',') => *i += 1,
                    Some(b']') => {
                        *i += 1;
                        return Ok(Json::Array(items));
                    }
                    _ => return Err("expected , or ] in array".to_string()),
                }
            }
        }
        Some(b'{') => parse_object(b, i).map(Json::Object),
        Some(_) => {
            // null / true / false / number — opaque scalar
            while *i < b.len()
                && !matches!(b[*i], b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t')
            {
                *i += 1;
            }
            Ok(Json::Other)
        }
        None => Err("unexpected end of input".to_string()),
    }
}

fn parse_object(b: &[u8], i: &mut usize) -> Result<Vec<(String, Json)>, String> {
    skip_ws(b, i);
    if b.get(*i) != Some(&b'{') {
        return Err("expected {".to_string());
    }
    *i += 1;
    let mut fields = Vec::new();
    loop {
        skip_ws(b, i);
        if b.get(*i) == Some(&b'}') {
            *i += 1;
            return Ok(fields);
        }
        let key = parse_string(b, i)?;
        skip_ws(b, i);
        if b.get(*i) != Some(&b':') {
            return Err("expected :".to_string());
        }
        *i += 1;
        let value = parse_value(b, i)?;
        fields.push((key, value));
        skip_ws(b, i);
        match b.get(*i) {
            Some(b',') => *i += 1,
            Some(b'}') => {
                *i += 1;
                return Ok(fields);
            }
            _ => return Err("expected , or } in object".to_string()),
        }
    }
}

fn parse_string(b: &[u8], i: &mut usize) -> Result<String, String> {
    if b.get(*i) != Some(&b'"') {
        return Err("expected string".to_string());
    }
    *i += 1;
    let mut out = String::new();
    while *i < b.len() {
        match b[*i] {
            b'"' => {
                *i += 1;
                return Ok(out);
            }
            b'\\' => {
                *i += 1;
                match b.get(*i) {
                    Some(b'n') => out.push('\n'),
                    Some(b'r') => out.push('\r'),
                    Some(b't') => out.push('\t'),
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'/') => out.push('/'),
                    Some(b'u') => {
                        let hex = b
                            .get(*i + 1..*i + 5)
                            .and_then(|s| std::str::from_utf8(s).ok())
                            .ok_or("bad \\u escape")?;
                        let code = u32::from_str_radix(hex, 16).map_err(|_| "bad \\u escape")?;
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        *i += 4;
                    }
                    _ => return Err("bad escape".to_string()),
                }
                *i += 1;
            }
            _ => {
                // multi-byte UTF-8 passes through
                let start = *i;
                *i += 1;
                while *i < b.len() && (b[*i] & 0xC0) == 0x80 {
                    *i += 1;
                }
                out.push_str(std::str::from_utf8(&b[start..*i]).map_err(|_| "bad utf-8")?);
            }
        }
    }
    Err("unterminated string".to_string())
}
