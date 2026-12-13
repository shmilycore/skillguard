//! Project configuration (`.skillguard.toml`) and external rules
//! (`.skillguard/rules/*.toml`).
//!
//! Discovery: walk upward from the scan target until a directory containing
//! `.skillguard.toml` or a `.skillguard/rules/` directory is found. An
//! explicit `--config <path>` always wins; `--no-config` disables discovery.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use toml::Value as Toml;

use crate::models::{Category, Finding, Severity};
use crate::rules::base::{finding, iter_matches, ScanContext, SourceFile};

/// Fail threshold: `none` disables the gate entirely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailOn {
    Never,
    Level(Severity),
}

/// Everything a project can tune without recompiling.
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// Default `--fail-on` level (CLI flag wins).
    pub fail_on: Option<FailOn>,
    /// Baseline file, relative to the config directory.
    pub baseline: Option<PathBuf>,
    /// Rule ids to skip entirely.
    pub ignore_rules: Vec<String>,
    /// Extra exclude patterns (merged with `--exclude`).
    pub exclude: Vec<String>,
    /// Per-rule severity overrides.
    pub severity: HashMap<String, Severity>,
    /// External rules loaded from `.skillguard/rules/*.toml`.
    pub custom_rules: Vec<CustomRule>,
    /// Directory the config was discovered in (for resolving relative paths).
    pub base_dir: PathBuf,
}

/// One externally defined rule (regex + metadata).
#[derive(Debug, Clone)]
pub struct CustomRule {
    pub id: String,
    pub title: String,
    pub category: Category,
    pub severity: Severity,
    pub description: String,
    pub remediation: String,
    pub pattern: Regex,
    /// Restrict to files with these suffixes (e.g. `[".sh"]`). Empty = all.
    pub suffixes: Vec<String>,
}

impl CustomRule {
    pub fn check(&self, ctx: &ScanContext) -> Vec<Finding> {
        let targets: Vec<&SourceFile> = if self.suffixes.is_empty() {
            ctx.files.iter().collect()
        } else {
            ctx.files_by_suffix(&self.suffixes.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        };
        let mut out = Vec::new();
        for src in targets {
            for hit in iter_matches(&self.pattern, &src.text) {
                let chars: Vec<char> = hit.line.chars().collect();
                let snippet: String = chars.iter().take(160).collect();
                out.push(
                    finding(
                        &self.id,
                        self.category,
                        self.severity,
                        &self.remediation,
                        format!("{} ({})", self.description, self.title),
                        src.rel_path.clone(),
                    )
                    .line(hit.line_no)
                    .snippet(snippet.trim().to_string()),
                );
            }
        }
        out
    }
}

/// Config loading failure (bad TOML / bad schema) — surfaced as an error so
/// the CLI exits with a usage code rather than silently mis-scanning.
#[derive(Debug, Clone)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

const CONFIG_FILE: &str = ".skillguard.toml";

/// Walk up from `target` looking for `.skillguard.toml` or `.skillguard/rules/`.
pub fn discover_base_dir(target: &Path) -> Option<PathBuf> {
    let start = if target.is_file() {
        target.parent()?.to_path_buf()
    } else {
        target.to_path_buf()
    };
    let mut dir = crate::scanner::canonical(&start);
    loop {
        let cfg = dir.join(CONFIG_FILE);
        let rules = dir.join(".skillguard").join("rules");
        if cfg.is_file() || rules.is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Load configuration + external rules.
///
/// * `explicit` — a `--config` path (its directory also holds `.skillguard/rules/`).
/// * `target` — scan target used for discovery when `explicit` is `None`.
/// * `no_config` — skip everything and return defaults.
pub fn load(
    explicit: Option<&Path>,
    target: &Path,
    no_config: bool,
) -> Result<Config, ConfigError> {
    if no_config {
        return Ok(Config::default());
    }

    let base_dir = if let Some(path) = explicit {
        let p = crate::scanner::canonical(path);
        match p.parent() {
            Some(d) => d.to_path_buf(),
            None => {
                return Err(ConfigError(format!(
                    "cannot resolve config path {}",
                    path.display()
                )))
            }
        }
    } else {
        match discover_base_dir(target) {
            Some(d) => d,
            None => return Ok(Config::default()),
        }
    };

    let mut config = Config {
        base_dir: base_dir.clone(),
        ..Config::default()
    };

    let cfg_path = explicit
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| base_dir.join(CONFIG_FILE));
    if cfg_path.is_file() {
        let text = fs::read_to_string(&cfg_path)
            .map_err(|e| ConfigError(format!("cannot read {}: {e}", cfg_path.display())))?;
        parse_config(&text, &mut config, &cfg_path)?;
    } else if explicit.is_some() {
        return Err(ConfigError(format!(
            "config file not found: {}",
            cfg_path.display()
        )));
    }

    let rules_dir = base_dir.join(".skillguard").join("rules");
    if rules_dir.is_dir() {
        let mut files: Vec<PathBuf> = fs::read_dir(&rules_dir)
            .map_err(|e| ConfigError(format!("cannot read {}: {e}", rules_dir.display())))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .map(|x| x.eq_ignore_ascii_case("toml"))
                    .unwrap_or(false)
            })
            .collect();
        files.sort();
        let mut seen: HashMap<String, String> = HashMap::new();
        let builtin: std::collections::HashSet<String> = crate::rules::all_rules()
            .into_iter()
            .map(|r| r.id.to_string())
            .collect();
        for file in files {
            let text = fs::read_to_string(&file)
                .map_err(|e| ConfigError(format!("cannot read {}: {e}", file.display())))?;
            let rules = parse_rules_file(&text, &file)?;
            for rule in rules {
                if builtin.contains(&rule.id) {
                    return Err(ConfigError(format!(
                        "custom rule id `{}` collides with a built-in rule ({})",
                        rule.id,
                        file.display()
                    )));
                }
                if let Some(prev) = seen.get(&rule.id) {
                    return Err(ConfigError(format!(
                        "duplicate custom rule id `{}` ({} and {})",
                        rule.id,
                        prev,
                        file.display()
                    )));
                }
                seen.insert(rule.id.clone(), file.display().to_string());
                config.custom_rules.push(rule);
            }
        }
    }

    Ok(config)
}

fn parse_config(text: &str, config: &mut Config, path: &Path) -> Result<(), ConfigError> {
    let value: Toml = text
        .parse()
        .map_err(|e: toml::de::Error| ConfigError(format!("{}: {e}", path.display())))?;

    if let Some(v) = value.get("fail_on") {
        let s = v
            .as_str()
            .ok_or_else(|| ConfigError(format!("{}: fail_on must be a string", path.display())))?;
        config.fail_on = Some(parse_fail_on(s, path)?);
    }
    if let Some(v) = value.get("baseline") {
        let s = v
            .as_str()
            .ok_or_else(|| ConfigError(format!("{}: baseline must be a string", path.display())))?;
        config.baseline = Some(config.base_dir.join(s));
    }
    if let Some(v) = value.get("ignore_rules") {
        config.ignore_rules = string_list(v, path, "ignore_rules")?;
    }
    if let Some(v) = value.get("exclude") {
        config.exclude = string_list(v, path, "exclude")?;
    }
    if let Some(v) = value.get("severity") {
        let table = v.as_table().ok_or_else(|| {
            ConfigError(format!("{}: [severity] must be a table", path.display()))
        })?;
        for (key, val) in table {
            let s = val.as_str().ok_or_else(|| {
                ConfigError(format!(
                    "{}: severity.{} must be a string",
                    path.display(),
                    key
                ))
            })?;
            config.severity.insert(
                key.clone(),
                parse_severity(s, path, &format!("severity.{key}"))?,
            );
        }
    }
    Ok(())
}

fn string_list(v: &Toml, path: &Path, key: &str) -> Result<Vec<String>, ConfigError> {
    let arr = v.as_array().ok_or_else(|| {
        ConfigError(format!(
            "{}: {key} must be an array of strings",
            path.display()
        ))
    })?;
    let mut out = Vec::new();
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            ConfigError(format!(
                "{}: {key} must be an array of strings",
                path.display()
            ))
        })?;
        out.push(s.to_string());
    }
    Ok(out)
}

fn parse_severity(s: &str, path: &Path, key: &str) -> Result<Severity, ConfigError> {
    Severity::from_string(s).ok_or_else(|| {
        ConfigError(format!(
            "{}: {key} = {s:?} is not one of info|low|medium|high|critical",
            path.display()
        ))
    })
}

/// `fail_on` additionally accepts `none` (gate disabled).
fn parse_fail_on(s: &str, path: &Path) -> Result<FailOn, ConfigError> {
    if s.trim().eq_ignore_ascii_case("none") {
        return Ok(FailOn::Never);
    }
    match Severity::from_string(s) {
        Some(sev) => Ok(FailOn::Level(sev)),
        None => Err(ConfigError(format!(
            "{}: fail_on = {s:?} is not one of none|info|low|medium|high|critical",
            path.display()
        ))),
    }
}

fn parse_rules_file(text: &str, path: &Path) -> Result<Vec<CustomRule>, ConfigError> {
    let value: Toml = text
        .parse()
        .map_err(|e: toml::de::Error| ConfigError(format!("{}: {e}", path.display())))?;
    let entries = value
        .get("rule")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            ConfigError(format!(
                "{}: expected one or more [[rule]] tables",
                path.display()
            ))
        })?;

    let mut rules = Vec::new();
    for (idx, entry) in entries.iter().enumerate() {
        let need = |key: &str| -> Result<String, ConfigError> {
            entry
                .get(key)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .ok_or_else(|| {
                    ConfigError(format!(
                        "{}: rule #{} is missing required string field `{key}`",
                        path.display(),
                        idx + 1
                    ))
                })
        };
        let id = need("id")?;
        let title = need("title")?;
        let description = need("description")?;
        let pattern_src = need("pattern")?;
        let remediation = entry
            .get("remediation")
            .and_then(|v| v.as_str())
            .unwrap_or("Remove or rewrite the matched construct.")
            .to_string();
        let severity = match entry.get("severity") {
            Some(v) => {
                let s = v.as_str().ok_or_else(|| {
                    ConfigError(format!(
                        "{}: rule `{id}` severity must be a string",
                        path.display()
                    ))
                })?;
                parse_severity(s, path, &format!("rule `{id}` severity"))?
            }
            None => Severity::Medium,
        };
        let category = match entry.get("category").and_then(|v| v.as_str()) {
            Some("structure") => Category::Structure,
            Some("consistency") => Category::Consistency,
            Some("security") | None => Category::Security,
            Some(other) => {
                return Err(ConfigError(format!(
                    "{}: rule `{id}` category {other:?} must be structure|security|consistency",
                    path.display()
                )))
            }
        };
        let mut suffixes = Vec::new();
        if let Some(v) = entry.get("suffixes") {
            suffixes = string_list(v, path, &format!("rule `{id}` suffixes"))?;
            for s in &mut suffixes {
                if !s.starts_with('.') {
                    s.insert(0, '.');
                }
                *s = s.to_ascii_lowercase();
            }
        }
        let pattern = Regex::new(&pattern_src).map_err(|e| {
            ConfigError(format!(
                "{}: rule `{id}` pattern does not compile: {e}",
                path.display()
            ))
        })?;
        if id == "SGR000"
            || !id
                .chars()
                .next()
                .map(|c| c.is_ascii_alphabetic())
                .unwrap_or(false)
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(ConfigError(format!(
                "{}: rule id `{id}` is reserved or malformed (use letters, digits, `_`, `-`)",
                path.display()
            )));
        }
        rules.push(CustomRule {
            id,
            title,
            category,
            severity,
            description,
            remediation,
            pattern,
            suffixes,
        });
    }
    Ok(rules)
}

/// Combined active rule set: built-ins (minus ignored) + custom rules.
pub enum ActiveRule {
    BuiltIn(crate::rules::base::RuleDef),
    Custom(CustomRule),
}

impl ActiveRule {
    pub fn id(&self) -> &str {
        match self {
            ActiveRule::BuiltIn(r) => r.id,
            ActiveRule::Custom(r) => &r.id,
        }
    }

    pub fn category(&self) -> crate::models::Category {
        match self {
            ActiveRule::BuiltIn(r) => r.category,
            ActiveRule::Custom(r) => r.category,
        }
    }

    pub fn check(&self, ctx: &ScanContext) -> Vec<Finding> {
        match self {
            ActiveRule::BuiltIn(r) => (r.check)(ctx),
            ActiveRule::Custom(r) => r.check(ctx),
        }
    }
}

/// Build the rule list a scan should actually run.
pub fn active_rules(config: &Config) -> Vec<ActiveRule> {
    let ignored: std::collections::HashSet<&str> =
        config.ignore_rules.iter().map(|s| s.as_str()).collect();
    let mut out = Vec::new();
    for r in crate::rules::all_rules() {
        if !ignored.contains(r.id) {
            out.push(ActiveRule::BuiltIn(r));
        }
    }
    for r in &config.custom_rules {
        if !ignored.contains(r.id.as_str()) {
            out.push(ActiveRule::Custom(r.clone()));
        }
    }
    out
}
