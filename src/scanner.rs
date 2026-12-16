//! Skill discovery and scanning orchestration.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::frontmatter::{parse_frontmatter, Frontmatter};
use crate::models::{Category, Finding, ScanResult, Severity, SkillResult};
use crate::rules::base::{ScanContext, SourceFile};
use crate::VERSION;

pub const TEXT_SUFFIXES: &[&str] = &[
    ".md",
    ".markdown",
    ".txt",
    ".rst",
    ".py",
    ".sh",
    ".bash",
    ".zsh",
    ".ps1",
    ".bat",
    ".cmd",
    ".js",
    ".mjs",
    ".cjs",
    ".ts",
    ".tsx",
    ".jsx",
    ".rb",
    ".pl",
    ".php",
    ".go",
    ".rs",
    ".java",
    ".kt",
    ".yml",
    ".yaml",
    ".json",
    ".toml",
    ".ini",
    ".cfg",
    ".env",
    ".html",
    ".css",
    ".sql",
    ".graphql",
    ".csv",
];

pub const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    "dist",
    "build",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".idea",
    ".vscode",
];

pub const MAX_FILE_BYTES: u64 = 512 * 1024;
pub const MAX_FILES_PER_SKILL: usize = 300;

const SPECIAL_NAMES: &[&str] = &["makefile", "dockerfile", "procfile", "license", "copying"];

/// `std::fs::canonicalize` but without the Windows `\\?\` verbatim prefix,
/// so reports show `D:\...` like the reference implementation.
pub fn canonical(path: &Path) -> PathBuf {
    let p = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = p.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest.to_string())
    } else {
        p
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Standalone skill files (executables / scripts) outside SKILL.md packages
// ---------------------------------------------------------------------------

/// Extensions that identify a standalone skill file.
const STANDALONE_EXTS: &[&str] = &[
    // Windows executables & libraries
    "exe", "dll", "com", "scr", // Windows scripts
    "bat", "cmd", "ps1", // Unix scripts
    "sh", "bash", "zsh", "ksh", "fish", "command", // scripting runtimes
    "py", "pyw", "rb", "pl", "lua", "js", "mjs", "cjs", "ts",  // JVM
    "jar", // bare linux binaries commonly shipped with an extension
    "bin", "run",
];

/// Largest binary we will strings-scan (per file).
pub const MAX_BINARY_BYTES: u64 = 10 * 1024 * 1024;

/// A discovered skill: either a SKILL.md package directory or a single
/// executable / script file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillTarget {
    Package(PathBuf),
    Standalone(PathBuf),
}

/// True when `path` looks like a standalone skill (executable or script).
///
/// Extension whitelist first; extensionless files qualify via magic bytes
/// (PE `MZ`, ELF, Mach-O, shebang).
pub fn is_standalone_candidate(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if STANDALONE_EXTS.contains(&ext.as_str()) {
        return true;
    }
    if !ext.is_empty() {
        return false;
    }
    // Extensionless: sniff magic bytes (header only).
    let mut head = [0u8; 8];
    if let Ok(mut f) = fs::File::open(path) {
        use std::io::Read;
        let n = f.read(&mut head).unwrap_or(0);
        let h = &head[..n];
        return h.starts_with(b"MZ")
            || h.starts_with(b"\x7fELF")
            || h.starts_with(b"#!")
            || h.starts_with(&[0xfe, 0xed, 0xfa, 0xce])
            || h.starts_with(&[0xfe, 0xed, 0xfa, 0xcf])
            || h.starts_with(&[0xce, 0xfa, 0xed, 0xfe])
            || h.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
            || h.starts_with(&[0xca, 0xfe, 0xba, 0xbe]);
    }
    false
}

/// Pull printable strings out of a binary: ASCII runs and UTF-16LE runs
/// (Windows binaries frequently store text as UTF-16).
///
/// Runs that look like regex/pattern source (e.g. `(?i)`, `\s`, `[^`) are
/// dropped: security tools and rule engines carry their own pattern text in
/// the binary, and matching those would flag the scanner itself.
pub fn extract_strings(data: &[u8], min_len: usize) -> Vec<String> {
    let mut out = Vec::new();

    // ASCII runs (bytes 0x20..=0x7E).
    let mut start = 0usize;
    let mut in_run = false;
    for (i, &b) in data.iter().enumerate() {
        let printable = (0x20..=0x7e).contains(&b) || b == b'\t';
        if printable {
            if !in_run {
                start = i;
                in_run = true;
            }
        } else if in_run {
            if (min_len..=MAX_STRING_LEN).contains(&(i - start)) {
                let s = String::from_utf8_lossy(&data[start..i]).to_string();
                if !looks_like_pattern_source(&s) {
                    out.push(s);
                }
            }
            in_run = false;
        }
    }
    if in_run && (min_len..=MAX_STRING_LEN).contains(&(data.len() - start)) {
        let s = String::from_utf8_lossy(&data[start..]).to_string();
        if !looks_like_pattern_source(&s) {
            out.push(s);
        }
    }

    // UTF-16LE runs: printable-ASCII low byte followed by 0x00 high byte.
    let pairs = data.len() / 2;
    let mut i = 0usize;
    while i + 1 < pairs * 2 {
        let lo = data[i];
        let hi = data[i + 1];
        if ((0x20..=0x7e).contains(&lo) || lo == b'\t') && hi == 0 {
            let j = i;
            let mut k = i;
            while k + 1 < pairs * 2 {
                let lo2 = data[k];
                let hi2 = data[k + 1];
                if ((0x20..=0x7e).contains(&lo2) || lo2 == b'\t') && hi2 == 0 {
                    k += 2;
                } else {
                    break;
                }
            }
            let chars = (k - j) / 2;
            if (min_len..=MAX_STRING_LEN).contains(&chars) {
                let s: Vec<u8> = data[j..k].iter().step_by(2).cloned().collect();
                let s = String::from_utf8_lossy(&s).to_string();
                if !looks_like_pattern_source(&s) {
                    out.push(s);
                }
            }
            i = k;
        } else {
            i += 2;
        }
    }

    out
}

/// Maximum kept string length from binaries. Real commands and secrets are
/// short NUL-terminated strings; very long printable runs are documentation
/// blobs (which may *mention* dangerous commands) and only add noise.
const MAX_STRING_LEN: usize = 512;

/// True for strings that are regex/pattern source rather than real commands.
///
/// Deliberately conservative: only recognisable regex sigils count, so real
/// Windows paths (`C:\temp\x.ps1`) and ordinary commands pass through.
fn looks_like_pattern_source(s: &str) -> bool {
    const ARTIFACTS: &[&str] = &[
        "(?", r"\s", r"\d", r"\w", r"\S", r"\W", r"\D", r"\b", "[^", r"\|", r"\.",
    ];
    ARTIFACTS.iter().any(|a| s.contains(a))
}

/// True when `path` is the skillguard executable currently running — or a
/// byte-identical renamed copy of it. The scanner never audits itself: its
/// binary embeds every rule pattern and would self-report garbage findings.
pub fn is_self(path: &Path) -> bool {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(_) => return false,
    };
    if canonical(path) == canonical(&exe) {
        return true;
    }
    same_file_content(path, &exe)
}

fn same_file_content(a: &Path, b: &Path) -> bool {
    let (ma, mb) = match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) => (x, y),
        _ => return false,
    };
    if ma.len() != mb.len() {
        return false;
    }
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn is_probably_binary(path: &Path) -> bool {
    match fs::read(path) {
        Ok(data) => {
            let head = &data[..data.len().min(8192)];
            head.contains(&0)
        }
        Err(_) => false,
    }
}

/// Discover every skill form under `target`: SKILL.md packages plus
/// standalone executable/script files that no package already owns.
pub fn discover_all(target: &Path) -> Vec<SkillTarget> {
    let resolved = canonical(target);
    if resolved.is_file() {
        let is_skill_md = resolved
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase() == "skill.md")
            .unwrap_or(false);
        if is_skill_md {
            return vec![SkillTarget::Package(
                resolved.parent().unwrap_or(&resolved).to_path_buf(),
            )];
        }
        return if is_standalone_candidate(&resolved) && !is_self(&resolved) {
            vec![SkillTarget::Standalone(resolved)]
        } else {
            Vec::new()
        };
    }
    if !resolved.exists() {
        return Vec::new();
    }

    let packages = discover_skills(&resolved);
    let package_set: HashSet<PathBuf> = packages.iter().cloned().collect();
    let mut out: Vec<SkillTarget> = packages.into_iter().map(SkillTarget::Package).collect();
    let mut standalones = Vec::new();
    // If the target itself is a package, it owns every file inside it.
    if !package_set.contains(&resolved) {
        collect_standalone(&resolved, &package_set, &mut standalones);
    }
    standalones.sort();
    out.extend(standalones.into_iter().map(SkillTarget::Standalone));
    out
}

fn collect_standalone(dir: &Path, packages: &HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    // A package owns every file inside it — those are scanned with the package.
    if packages.contains(&canonical(dir)) {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut names: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .collect();
    names.sort();
    for (name, path) in names {
        if path.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') && !is_symlink(&path) {
                collect_standalone(&path, packages, out);
            }
        } else if is_standalone_candidate(&path) && !is_self(&path) && !is_symlink(&path) {
            out.push(path);
        }
    }
}

/// Return skill directories under `target` (or `[target]` itself).
///
/// Nested skills (a SKILL.md inside another skill's tree) are returned too,
/// so nothing is silently skipped.
pub fn discover_skills(target: &Path) -> Vec<PathBuf> {
    let resolved = canonical(target);
    if resolved.is_file() {
        let is_skill_md = resolved
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase() == "skill.md")
            .unwrap_or(false);
        return if is_skill_md {
            vec![resolved.parent().unwrap_or(&resolved).to_path_buf()]
        } else {
            Vec::new()
        };
    }
    if !resolved.exists() {
        return Vec::new();
    }
    let mut found = Vec::new();
    walk_for_skills(&resolved, &mut found);
    found.sort();
    found
}

fn walk_for_skills(root: &Path, found: &mut Vec<PathBuf>) {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(canonical(root));
    walk_for_skills_inner(root, found, &mut seen);
}

fn walk_for_skills_inner(root: &Path, found: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    let mut dirs = Vec::new();
    let mut has_skill_md = false;
    if let Ok(entries) = fs::read_dir(root) {
        let mut names: Vec<(String, PathBuf)> = entries
            .filter_map(|e| e.ok())
            .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
            .collect();
        names.sort();
        for (name, path) in names {
            if path.is_dir() {
                // Do not descend through symlinked dirs (os.walk followlinks=False);
                // the visited set additionally breaks junction/cycles.
                if !SKIP_DIRS.contains(&name.as_str())
                    && !name.starts_with('.')
                    && !is_symlink(&path)
                    && seen.insert(canonical(&path))
                {
                    dirs.push(path);
                }
            } else if name.eq_ignore_ascii_case("skill.md") {
                has_skill_md = true;
            }
        }
    }
    if has_skill_md {
        found.push(root.to_path_buf());
    }
    for d in dirs {
        walk_for_skills_inner(&d, found, seen);
    }
}

/// Options controlling one scan (CLI flags + discovered project config).
#[derive(Debug, Default)]
pub struct ScanOptions {
    /// Extra exclude patterns from `--exclude`.
    pub exclude: Vec<String>,
    /// Disable `.skillguard.toml` / `.skillguard/rules/` discovery.
    pub no_config: bool,
    /// Explicit `--config` path.
    pub config_path: Option<PathBuf>,
    /// Loaded baseline used to mark existing findings.
    pub baseline: Option<crate::baseline::Baseline>,
    /// Rule ids that must never run (CLI-level, merged with config).
    pub ignore_rules: Vec<String>,
    /// Report only these rule categories (default: everything).
    pub focus: crate::models::Focus,
}

/// Scan one skill or a tree of skills under `target`.
pub fn scan_path(target: &Path, opts: &ScanOptions) -> Result<ScanResult, String> {
    if !target.exists() {
        return Err(format!("path does not exist: {}", target.display()));
    }
    let mut config = crate::config::load(opts.config_path.as_deref(), target, opts.no_config)
        .map_err(|e| e.0)?;
    for id in &opts.ignore_rules {
        if !config.ignore_rules.contains(id) {
            config.ignore_rules.push(id.clone());
        }
    }

    let targets = discover_all(target);
    let mut result = ScanResult {
        target: target.display().to_string(),
        skills: Vec::new(),
        tool_version: VERSION.to_string(),
    };
    let rules = crate::config::active_rules(&config);

    let mut exclude: Vec<String> = opts.exclude.clone();
    exclude.extend(config.exclude.iter().cloned());
    let exclude_set: HashSet<String> = exclude
        .iter()
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect();

    for target in &targets {
        match target {
            SkillTarget::Package(skill_dir) => {
                result
                    .skills
                    .push(scan_skill(skill_dir, &rules, &exclude_set, &config));
            }
            SkillTarget::Standalone(file) => {
                result.skills.push(scan_standalone(file, &rules, &config));
            }
        }
    }
    if let Some(baseline) = &opts.baseline {
        for skill in &mut result.skills {
            baseline.mark(&mut skill.findings);
        }
    }
    // Focus filter: drop findings outside the requested categories and
    // re-score so the visible grade matches what the report shows.
    if opts.focus != crate::models::Focus::All {
        for skill in &mut result.skills {
            skill.findings.retain(|f| opts.focus.keeps(f.category));
            skill.score = compute_score(&skill.findings);
            skill.grade = grade_for(skill.score);
        }
    }
    Ok(result)
}

fn scan_skill(
    skill_dir: &Path,
    rules: &[crate::config::ActiveRule],
    exclude_set: &HashSet<String>,
    config: &crate::config::Config,
) -> SkillResult {
    let mut skill_md = skill_dir.join("SKILL.md");
    if !skill_md.is_file() {
        let alt = skill_dir.join("skill.md");
        if alt.is_file() {
            skill_md = alt;
        }
    }

    let files = collect_files(skill_dir, exclude_set);
    let rel_map: std::collections::HashMap<PathBuf, &SourceFile> =
        files.iter().map(|f| (f.path.clone(), f)).collect();

    let mut warnings: Vec<String> = Vec::new();
    let mut frontmatter: Frontmatter = Frontmatter::new();
    let mut body = String::new();
    let mut name = skill_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    // A symlinked SKILL.md is never followed: it can point at a local
    // secret outside the repo. Treated as missing instead.
    let skill_md_src = if skill_md.is_file() && !is_symlink(&skill_md) {
        let canonical_md = canonical(&skill_md);
        let src_owned: SourceFile = match rel_map.get(&canonical_md) {
            Some(s) => (*s).clone(),
            None => SourceFile {
                path: skill_md.clone(),
                rel_path: "SKILL.md".to_string(),
                text: read_text(&skill_md).unwrap_or_default(),
            },
        };
        match parse_frontmatter(&src_owned.text) {
            Ok((fm, b)) => {
                frontmatter = fm;
                body = b;
            }
            Err(exc) => {
                warnings.push(format!("frontmatter parse error: {exc}"));
                body = src_owned.text.clone();
            }
        }
        if let Some(raw_name) = frontmatter.get("name").and_then(|v| v.as_str()) {
            if !raw_name.trim().is_empty() {
                name = raw_name.trim().to_string();
            }
        }
        src_owned
    } else {
        SourceFile {
            path: skill_md.clone(),
            rel_path: "SKILL.md".to_string(),
            text: String::new(),
        }
    };

    let ctx = ScanContext {
        skill_dir: skill_dir.to_path_buf(),
        skill_name: name.clone(),
        frontmatter,
        body,
        skill_md: skill_md_src,
        files,
        parse_warnings: warnings,
    };

    let mut findings: Vec<Finding> = Vec::new();
    for rule in rules {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rule.check(&ctx)));
        match outcome {
            Ok(mut got) => findings.append(&mut got),
            Err(_) => findings.push(Finding {
                rule_id: "SGR000".to_string(),
                severity: Severity::Info,
                category: Category::Structure,
                message: format!("rule {} crashed", rule.id()),
                file: "skillguard".to_string(),
                line: None,
                snippet: None,
                remediation: None,
                baselined: false,
            }),
        }
    }

    // Apply project-level severity overrides (`.skillguard.toml [severity]`).
    for f in &mut findings {
        if let Some(overridden) = config.severity.get(&f.rule_id) {
            f.severity = *overridden;
        }
    }

    findings.sort_by(|a, b| {
        let ka = (
            std::cmp::Reverse(a.severity.rank()),
            a.rule_id.clone(),
            a.file.clone(),
            a.line.unwrap_or(0),
        );
        let kb = (
            std::cmp::Reverse(b.severity.rank()),
            b.rule_id.clone(),
            b.file.clone(),
            b.line.unwrap_or(0),
        );
        ka.cmp(&kb)
    });

    let files_scanned: Vec<String> = ctx.files.iter().map(|f| f.rel_path.clone()).collect();

    let mut skill_result = SkillResult {
        skill_path: skill_dir.display().to_string(),
        skill_name: name,
        kind: crate::models::SkillKind::Package,
        findings,
        files_scanned,
        score: 100,
        grade: "A".to_string(),
        error: None,
    };
    if !skill_md.is_file() {
        skill_result.error = Some("SKILL.md missing".to_string());
        skill_result.score = 0;
        skill_result.grade = "F".to_string();
    } else {
        skill_result.score = compute_score(&skill_result.findings);
        skill_result.grade = grade_for(skill_result.score);
    }
    skill_result
}

/// Scan one standalone skill file (executable or script).
///
/// Only security-category rules run: structure/consistency rules are about
/// SKILL.md packages and would misreport an executable. Binaries are audited
/// through extracted strings (ASCII + UTF-16LE); text scripts keep real line
/// numbers.
fn scan_standalone(
    path: &Path,
    rules: &[crate::config::ActiveRule],
    config: &crate::config::Config,
) -> SkillResult {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut error: Option<String> = None;
    let binary = is_probably_binary(path);
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    let text = if binary {
        if size > MAX_BINARY_BYTES {
            error = Some(format!(
                "binary too large to scan (limit {} MB)",
                MAX_BINARY_BYTES / (1024 * 1024)
            ));
            String::new()
        } else {
            match fs::read(path) {
                Ok(data) => extract_strings(&data, 4).join("\n"),
                Err(e) => {
                    error = Some(format!("could not be read: {e}"));
                    String::new()
                }
            }
        }
    } else {
        match read_text(path) {
            Some(t) => t,
            None => {
                error = Some("could not be read".to_string());
                String::new()
            }
        }
    };

    let src = SourceFile {
        path: path.to_path_buf(),
        rel_path: name.clone(),
        text: text.clone(),
    };
    let ctx = ScanContext {
        skill_dir: path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".")),
        skill_name: name.clone(),
        frontmatter: Frontmatter::new(),
        body: text,
        skill_md: src.clone(),
        files: vec![src],
        parse_warnings: Vec::new(),
    };

    let mut findings: Vec<Finding> = Vec::new();
    for rule in rules {
        if rule.category() != Category::Security {
            continue;
        }
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rule.check(&ctx)));
        match outcome {
            Ok(mut got) => findings.append(&mut got),
            Err(_) => findings.push(Finding {
                rule_id: "SGR000".to_string(),
                severity: Severity::Info,
                category: Category::Structure,
                message: format!("rule {} crashed", rule.id()),
                file: "skillguard".to_string(),
                line: None,
                snippet: None,
                remediation: None,
                baselined: false,
            }),
        }
    }

    for f in &mut findings {
        if let Some(overridden) = config.severity.get(&f.rule_id) {
            f.severity = *overridden;
        }
    }
    findings.sort_by(|a, b| {
        let ka = (
            std::cmp::Reverse(a.severity.rank()),
            a.rule_id.clone(),
            a.file.clone(),
            a.line.unwrap_or(0),
        );
        let kb = (
            std::cmp::Reverse(b.severity.rank()),
            b.rule_id.clone(),
            b.file.clone(),
            b.line.unwrap_or(0),
        );
        ka.cmp(&kb)
    });

    let mut skill_result = SkillResult {
        skill_path: path.display().to_string(),
        skill_name: name,
        kind: crate::models::SkillKind::Standalone,
        findings,
        files_scanned: vec![ctx.skill_md.rel_path.clone()],
        score: 100,
        grade: "A".to_string(),
        error,
    };
    if skill_result.error.is_some() {
        skill_result.score = 0;
        skill_result.grade = "F".to_string();
    } else {
        skill_result.score = compute_score(&skill_result.findings);
        skill_result.grade = grade_for(skill_result.score);
    }
    skill_result
}

pub fn compute_score(findings: &[Finding]) -> i32 {
    let mut score = 100;
    for f in findings {
        score -= f.severity.penalty();
    }
    score.clamp(0, 100)
}

pub fn grade_for(score: i32) -> String {
    match score {
        s if s >= 90 => "A".to_string(),
        s if s >= 80 => "B".to_string(),
        s if s >= 70 => "C".to_string(),
        s if s >= 60 => "D".to_string(),
        _ => "F".to_string(),
    }
}

fn collect_files(skill_dir: &Path, exclude_set: &HashSet<String>) -> Vec<SourceFile> {
    let mut collected: Vec<SourceFile> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(canonical(skill_dir));
    collect_walk(skill_dir, skill_dir, exclude_set, &mut collected, &mut seen);
    collected
}

fn collect_walk(
    skill_dir: &Path,
    root: &Path,
    exclude_set: &HashSet<String>,
    collected: &mut Vec<SourceFile>,
    seen: &mut HashSet<PathBuf>,
) {
    if collected.len() >= MAX_FILES_PER_SKILL {
        return;
    }
    let entries = match fs::read_dir(root) {
        Ok(e) => e,
        Err(_) => return,
    };
    let mut names: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .collect();
    names.sort();

    let mut subdirs: Vec<PathBuf> = Vec::new();
    for (fname, path) in names {
        if collected.len() >= MAX_FILES_PER_SKILL {
            return;
        }
        if path.is_dir() {
            if SKIP_DIRS.contains(&fname.as_str()) || fname.starts_with('.') || is_symlink(&path) {
                continue;
            }
            // Nested skills are audited on their own; do not double-count them.
            if path.join("SKILL.md").is_file() || path.join("skill.md").is_file() {
                continue;
            }
            // Break junction / symlink cycles via the visited set.
            if !seen.insert(canonical(&path)) {
                continue;
            }
            subdirs.push(path);
            continue;
        }
        let rel = path
            .strip_prefix(skill_dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if excluded(&rel, exclude_set) {
            continue;
        }
        // Never follow file symlinks: a hostile repo can point one at
        // ~/.ssh/id_rsa (or any local secret) and exfiltrate it through the
        // report. Real skill content is regular files only.
        if is_symlink(&path) {
            continue;
        }
        let suffix = {
            let name = fname.clone();
            match name.rfind('.') {
                Some(pos) if pos > 0 => name[pos..].to_ascii_lowercase(),
                _ => String::new(),
            }
        };
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !suffix.is_empty()
            && !TEXT_SUFFIXES.contains(&suffix.as_str())
            && !SPECIAL_NAMES.contains(&fname.to_ascii_lowercase().as_str())
        {
            // Non-text file: executables/libraries inside a package are still
            // audited through extracted strings (secrets live in binaries too).
            if is_standalone_candidate(&path) && meta.len() <= MAX_BINARY_BYTES && !is_self(&path) {
                if let Ok(data) = fs::read(&path) {
                    collected.push(SourceFile {
                        path: canonical(&path),
                        rel_path: rel,
                        text: extract_strings(&data, 4).join("\n"),
                    });
                }
            }
            continue;
        }
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let text = match read_text(&path) {
            Some(t) => t,
            None => continue,
        };
        collected.push(SourceFile {
            path: canonical(&path),
            rel_path: rel,
            text,
        });
    }
    for d in subdirs {
        if collected.len() >= MAX_FILES_PER_SKILL {
            return;
        }
        collect_walk(skill_dir, &d, exclude_set, collected, seen);
    }
}

fn excluded(rel: &str, exclude_set: &HashSet<String>) -> bool {
    let rel_norm = rel.replace('\\', "/");
    for pattern in exclude_set {
        if pattern.is_empty() {
            continue;
        }
        if rel_norm.contains(pattern.as_str()) {
            return true;
        }
        if glob_match(&rel_norm, pattern) {
            return true;
        }
    }
    false
}

/// `Path.match`-style glob: pattern components match a suffix of the path
/// components, with `*` / `?` wildcards per component.
fn glob_match(rel_norm: &str, pattern: &str) -> bool {
    let path_parts: Vec<&str> = rel_norm.split('/').collect();
    let pat_parts: Vec<&str> = pattern.split('/').collect();
    if pat_parts.len() > path_parts.len() {
        return false;
    }
    let offset = path_parts.len() - pat_parts.len();
    for (i, pat) in pat_parts.iter().enumerate() {
        if !component_match(path_parts[offset + i], pat) {
            return false;
        }
    }
    true
}

fn component_match(text: &str, pat: &str) -> bool {
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pat.chars().collect();
    fn m(t: &[char], p: &[char]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        if p[0] == '*' {
            for skip in 0..=t.len() {
                if m(&t[skip..], &p[1..]) {
                    return true;
                }
            }
            return false;
        }
        if t.is_empty() {
            return false;
        }
        if p[0] == '?' || p[0] == t[0] {
            return m(&t[1..], &p[1..]);
        }
        false
    }
    m(&t, &p)
}

fn read_text(path: &Path) -> Option<String> {
    let data = fs::read(path).ok()?;
    if data.len() >= 8192 && data[..8192].contains(&0) {
        return None;
    }
    if data.len() < 8192 && data.contains(&0) {
        return None;
    }
    if let Ok(s) = std::str::from_utf8(&data) {
        return Some(s.to_string());
    }
    // utf-8-sig adds nothing beyond utf-8 for the fallback chain; try gb18030.
    let (cow, _, had_errors) = encoding_rs::GB18030.decode(&data);
    if !had_errors {
        return Some(cow.into_owned());
    }
    // latin-1: every byte maps to a code point.
    Some(data.iter().map(|&b| b as char).collect())
}
