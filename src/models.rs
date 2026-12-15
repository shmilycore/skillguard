//! Data models shared across skillguard.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    /// Sort rank: higher = more severe (matches Python `Severity.rank`).
    pub fn rank(self) -> u8 {
        match self {
            Severity::Info => 0,
            Severity::Low => 1,
            Severity::Medium => 2,
            Severity::High => 3,
            Severity::Critical => 4,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }

    /// Score penalty applied per finding of this severity.
    pub fn penalty(self) -> i32 {
        match self {
            Severity::Critical => 25,
            Severity::High => 12,
            Severity::Medium => 6,
            Severity::Low => 2,
            Severity::Info => 0,
        }
    }

    /// Parse the CLI-facing name (`critical`, `low`, ...). Case-insensitive.
    pub fn from_string(value: &str) -> Option<Severity> {
        match value.trim().to_ascii_lowercase().as_str() {
            "info" => Some(Severity::Info),
            "low" => Some(Severity::Low),
            "medium" => Some(Severity::Medium),
            "high" => Some(Severity::High),
            "critical" => Some(Severity::Critical),
            _ => None,
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Structure,
    Security,
    Consistency,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Structure => "structure",
            Category::Security => "security",
            Category::Consistency => "consistency",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub category: Category,
    pub message: String,
    pub file: String,
    pub line: Option<usize>,
    pub snippet: Option<String>,
    pub remediation: Option<String>,
    /// True when this finding is already recorded in the baseline file and
    /// therefore must not trip the CI gate.
    pub baselined: bool,
}

impl Finding {
    pub fn line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn snippet(mut self, snippet: impl Into<String>) -> Self {
        self.snippet = Some(snippet.into());
        self
    }

    pub fn severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }
}

/// Which rule categories a scan reports. Quality categories (structure /
/// consistency) are noise for individual users, so `report` and the
/// double-click flow default to `Security`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    /// Every rule (default for `scan`, keeps CI behaviour unchanged).
    #[default]
    All,
    /// Only security findings (secrets / dangerous commands / injection).
    Security,
    /// Only quality findings (structure + consistency).
    Quality,
}

impl Focus {
    pub fn from_string(value: &str) -> Option<Focus> {
        match value.trim().to_ascii_lowercase().as_str() {
            "all" => Some(Focus::All),
            "security" | "sec" => Some(Focus::Security),
            "quality" | "qual" => Some(Focus::Quality),
            _ => None,
        }
    }

    /// True when a finding of this category should be kept.
    pub fn keeps(self, category: Category) -> bool {
        match self {
            Focus::All => true,
            Focus::Security => category == Category::Security,
            Focus::Quality => category != Category::Security,
        }
    }

    /// Short label for report footers ("only security findings shown").
    pub fn label(self) -> &'static str {
        match self {
            Focus::All => "all",
            Focus::Security => "security only",
            Focus::Quality => "quality only",
        }
    }
}

/// What form a skill comes in: a SKILL.md package or a standalone file
/// (executable / script) audited on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillKind {
    Package,
    Standalone,
}

impl SkillKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SkillKind::Package => "package",
            SkillKind::Standalone => "standalone",
        }
    }
}

/// Audit result for a single skill directory.
#[derive(Debug, Clone)]
pub struct SkillResult {
    pub skill_path: String,
    pub skill_name: String,
    pub kind: SkillKind,
    pub findings: Vec<Finding>,
    pub files_scanned: Vec<String>,
    pub score: i32,
    pub grade: String,
    pub error: Option<String>,
}

impl SkillResult {
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    pub fn summary_counts(&self) -> (usize, usize, usize, usize, usize, usize) {
        (
            self.findings.len(),
            self.count(Severity::Critical),
            self.count(Severity::High),
            self.count(Severity::Medium),
            self.count(Severity::Low),
            self.count(Severity::Info),
        )
    }
}

/// Aggregate result for one or more skills.
#[derive(Debug, Clone)]
pub struct ScanResult {
    pub target: String,
    pub skills: Vec<SkillResult>,
    pub tool_version: String,
}

impl ScanResult {
    pub fn total_findings(&self) -> usize {
        self.skills.iter().map(|s| s.findings.len()).sum()
    }

    pub fn total_count(&self, severity: Severity) -> usize {
        self.skills.iter().map(|s| s.count(severity)).sum()
    }

    pub fn worst_score(&self) -> i32 {
        self.skills.iter().map(|s| s.score).min().unwrap_or(100)
    }
}
