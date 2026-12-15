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

pub(crate) fn fnv1a64(data: &[u8]) -> u64 {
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

// --- extraction over the shared JSON reader --------------------------------

fn parse_json(text: &str, path: &Path) -> Result<Baseline, String> {
    use crate::json::{self, Json};

    let root = json::parse(text)?;

    let findings = root
        .get("findings")
        .ok_or_else(|| format!("{}: missing `findings` array", path.display()))?;
    let arr = findings.as_array().ok_or("findings must be an array")?;

    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut entries = Vec::new();
    for item in arr {
        let fields = match item {
            Json::Object(o) => o,
            _ => return Err("each finding must be an object".to_string()),
        };
        let get = |key: &str| -> Option<String> {
            fields
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.as_str().map(|s| s.to_string()))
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
    Ok(Baseline { counts, entries })
}
