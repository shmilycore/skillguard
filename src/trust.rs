//! Trust store: "install-time" fingerprints for installed skills.
//!
//! `skillguard trust <path>` records what a skill looks like right after
//! installation (content hash + the security findings it already had).
//! `skillguard check` re-examines every trusted skill and only complains when
//! the content changed *and* the change introduced security findings that
//! were not there at trust time — a lightweight supply-chain tripwire for
//! individual users.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::baseline::{fingerprint, fnv1a64};
use crate::models::{Category, Finding, ScanResult};

/// One trusted skill.
#[derive(Debug, Clone)]
pub struct TrustEntry {
    pub path: String,
    pub name: String,
    pub content_hash: String,
    /// Fingerprints of every security finding present at trust time.
    pub sec_fingerprints: Vec<String>,
    /// Unix seconds.
    pub trusted_at: u64,
}

/// Result of re-checking one trusted skill.
#[derive(Debug, Clone)]
pub enum CheckStatus {
    /// Byte-identical to trust time.
    Unchanged,
    /// Content changed, but no new security findings appeared.
    ChangedNoNewRisks,
    /// Content changed AND new security findings appeared.
    ChangedWithNewRisks { new: Vec<Finding> },
    /// The path no longer exists.
    Missing,
}

// ---------------------------------------------------------------------------
// store location + (de)serialisation
// ---------------------------------------------------------------------------

/// `~/.skillguard/trust.json` (USERPROFILE on Windows, HOME elsewhere).
/// `SKILLGUARD_TRUST_STORE` overrides the location (used by tests).
pub fn store_path() -> PathBuf {
    if let Ok(p) = std::env::var("SKILLGUARD_TRUST_STORE") {
        return PathBuf::from(p);
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    Path::new(&home).join(".skillguard").join("trust.json")
}

pub fn load(path: &Path) -> Result<Vec<TrustEntry>, String> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let value = crate::json::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let entries = match value.get("entries").and_then(|v| v.as_array()) {
        Some(a) => a.clone(),
        None => return Ok(Vec::new()),
    };
    let mut out = Vec::new();
    for item in &entries {
        let path = item.str_field("path").ok_or("trust entry missing `path`")?;
        let name = item.str_field("name").unwrap_or_default();
        let content_hash = item.str_field("content_hash").unwrap_or_default();
        let trusted_at = item.int_field("trusted_at").unwrap_or(0).max(0) as u64;
        let mut sec_fingerprints = Vec::new();
        if let Some(fps) = item.get("sec_fingerprints").and_then(|v| v.as_array()) {
            for fp in fps {
                if let Some(s) = fp.as_str() {
                    sec_fingerprints.push(s.to_string());
                }
            }
        }
        out.push(TrustEntry {
            path,
            name,
            content_hash,
            sec_fingerprints,
            trusted_at,
        });
    }
    Ok(out)
}

/// JSON string literal with escaping (mirrors report.rs's `json_str`).
fn jstr(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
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

pub fn save(path: &Path, entries: &[TrustEntry]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut s = String::from("{\n  \"version\": 1,\n  \"entries\": [\n");
    for (n, e) in entries.iter().enumerate() {
        s.push_str("    {\n");
        s.push_str(&format!("      \"path\": {},\n", jstr(&e.path)));
        s.push_str(&format!("      \"name\": {},\n", jstr(&e.name)));
        s.push_str(&format!(
            "      \"content_hash\": {},\n",
            jstr(&e.content_hash)
        ));
        s.push_str(&format!("      \"trusted_at\": {},\n", e.trusted_at));
        s.push_str("      \"sec_fingerprints\": [");
        for (m, fp) in e.sec_fingerprints.iter().enumerate() {
            if m > 0 {
                s.push_str(", ");
            }
            s.push_str(&jstr(fp));
        }
        s.push_str("]\n");
        s.push_str(if n + 1 < entries.len() {
            "    },\n"
        } else {
            "    }\n"
        });
    }
    s.push_str("  ]\n}\n");
    fs::write(path, s).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// hashing + checking
// ---------------------------------------------------------------------------

/// FNV-1a over the whole directory tree (or the single file), path-sensitive.
pub fn content_hash(path: &Path) -> String {
    let mut acc: u64 = 0xcbf2_9ce4_8422_2325;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    collect(path, path, &mut files);
    files.sort();
    for (rel, file) in &files {
        let data = fs::read(file).unwrap_or_default();
        acc = fnv1a64(&[&acc.to_le_bytes()[..], rel.as_bytes(), &data].concat());
    }
    format!("{acc:016x}")
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    if dir.is_file() {
        let rel = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        out.push((rel, dir.to_path_buf()));
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };
    for item in rd.flatten() {
        let p = item.path();
        let meta = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect(root, &p, out);
        } else if meta.is_file() {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, p));
        }
    }
}

/// Security fingerprints of a scan result (all skills combined).
pub fn sec_fingerprints(result: &ScanResult) -> Vec<String> {
    let mut out: Vec<String> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter())
        .filter(|f| f.category == Category::Security)
        .map(fingerprint)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Re-check one trusted skill against its record.
pub fn check(entry: &TrustEntry, opts: &crate::scanner::ScanOptions) -> CheckStatus {
    let path = Path::new(&entry.path);
    if !path.exists() {
        return CheckStatus::Missing;
    }
    if content_hash(path) == entry.content_hash {
        return CheckStatus::Unchanged;
    }
    let result = match crate::scanner::scan_path(path, opts) {
        Ok(r) => r,
        Err(_) => return CheckStatus::ChangedNoNewRisks,
    };
    let known: HashSet<&str> = entry.sec_fingerprints.iter().map(|s| s.as_str()).collect();
    let new: Vec<Finding> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter())
        .filter(|f| f.category == Category::Security)
        .filter(|f| {
            let h = fingerprint(f);
            !known.contains(h.as_str())
        })
        .cloned()
        .collect();
    if new.is_empty() {
        CheckStatus::ChangedNoNewRisks
    } else {
        CheckStatus::ChangedWithNewRisks { new }
    }
}

/// Unix seconds now.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `YYYY-MM-DD` from unix seconds (proleptic Gregorian, good enough for logs).
pub fn date_str(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
