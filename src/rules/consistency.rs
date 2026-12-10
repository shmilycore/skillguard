//! Cross-modal consistency rules (description vs. implementation,
//! CON001-CON003).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use regex::Regex;

use super::base::{finding, split_lines_py, RuleDef, ScanContext};
use crate::frontmatter::Value;
use crate::models::{Category, Finding, Severity};

const KNOWN_TOOLS: &[&str] = &[
    "read",
    "write",
    "edit",
    "bash",
    "glob",
    "grep",
    "websearch",
    "webfetch",
    "task",
    "agent",
    "skill",
    "notebookedit",
    "todoread",
    "todowrite",
    "askuserquestion",
    "present_files",
    "show_widget",
];

const READ_ONLY_CLAIM_RE: &str = r"(?i)(?:read[- ]only\s+(?:skill|mode|analysis|review|inspection|tool|session)|(?:this|the)\s+skill\s+(?:is|remains|stays)\s+read[- ]only|(?:does|will)\s+not\s+(?:modify|write|change|alter|mutate)\s+(?:the\s+)?(?:file|source|repo|working)|never\s+(?:writes?|modifies?|deletes?|changes?)\s+(?:the\s+)?(?:file|source|repo|working)|仅读取|只读模式|只读分析|不会修改|不修改(?:任何)?文件)";

const DESTRUCTIVE_RE: &str = r"(?i)(?:\brm\s+-|\bunlink\s*\(|\bshutil\.rmtree\b|\bos\.remove\s*\(|\bos\.unlink\s*\(|\bRemove-Item\b|\bDeleteFile\b|\.unlink\(\)|\bdrop\s+(?:table|database)\b|\btruncate\s+table\b|\bdel\s+/[fqs]+\b)";

const TEMP_RE: &str = r"(?i)\btemp|tmp|temporary";

const NAMES: &str =
    "Read|Write|Edit|Bash|Glob|Grep|WebSearch|WebFetch|NotebookEdit|Task|TodoWrite|TodoRead|AskUserQuestion";

const CON001_REM: &str = "Make the declared tool list match what the instructions actually use.";
const CON002_REM: &str = "Either drop the read-only claim or remove the destructive operations.";
const CON003_REM: &str = "Split unrelated duties into separate skills.";

thread_local! {
    static CACHE: RefCell<HashMap<String, Regex>> = RefCell::new(HashMap::new());
}

fn cached(pattern: &str) -> Regex {
    CACHE.with(|c| {
        if let Some(re) = c.borrow().get(pattern) {
            return re.clone();
        }
        let re = Regex::new(pattern).unwrap();
        c.borrow_mut().insert(pattern.to_string(), re.clone());
        re
    })
}

fn truncate160(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let t: String = chars.iter().take(160).collect();
    t.trim().to_string()
}

/// Parse the `allowed-tools` frontmatter field. `None` = field absent /
/// unusable (matches the reference `_parse_allowed_tools`).
fn parse_allowed_tools(value: Option<&Value>) -> Option<Vec<String>> {
    match value? {
        Value::Str(s) => Some(
            Regex::new(r"[,\s]+")
                .unwrap()
                .split(s.trim())
                .filter(|p| !p.is_empty())
                .map(|p| p.to_string())
                .collect(),
        ),
        Value::List(items) => Some(items.iter().map(|v| v.to_py_str()).collect()),
        _ => None,
    }
}

fn check_con001(ctx: &ScanContext) -> Vec<Finding> {
    let declared = match parse_allowed_tools(ctx.frontmatter.get("allowed-tools")) {
        Some(d) => d,
        None => return Vec::new(),
    };
    let declared_l: HashSet<String> = declared.iter().map(|d| d.to_lowercase()).collect();

    let tool_call = cached(&format!(r"\b({NAMES})\s*\("));
    let tool_mention = cached(&format!(
        r"(?i)\b(?:use|call|via|through)\s+the\s+\*{{0,2}}`?({NAMES})`?\*{{0,2}}\s+tool\b"
    ));
    let code_mention = cached(&format!(r"[`*]{{1,2}}({NAMES})[`*]{{1,2}}"));
    let word = cached(&format!(r"\b({NAMES})\b"));

    let mut strict: HashSet<String> = HashSet::new();
    let mut loose: HashSet<String> = HashSet::new();
    for src in &ctx.files {
        for re in [&tool_call, &tool_mention, &code_mention] {
            for caps in re.captures_iter(&src.text) {
                if let Some(m) = caps.get(1) {
                    strict.insert(m.as_str().to_lowercase());
                }
            }
        }
        for caps in word.captures_iter(&src.text) {
            if let Some(m) = caps.get(1) {
                loose.insert(m.as_str().to_lowercase());
            }
        }
    }

    let meta = ["task", "todowrite", "todoread"];
    for m in meta {
        strict.remove(m);
        loose.remove(m);
    }

    let mut out = Vec::new();
    let mut undeclared: Vec<&String> = strict.difference(&declared_l).collect();
    undeclared.sort();
    if !undeclared.is_empty() {
        let list: Vec<&str> = undeclared.iter().map(|s| s.as_str()).collect();
        out.push(finding(
            "CON001",
            Category::Consistency,
            Severity::Medium,
            CON001_REM,
            format!(
                "body references tools not listed in `allowed-tools`: {}",
                list.join(", ")
            ),
            ctx.skill_md.rel_path.clone(),
        ));
    }

    let mut unused: Vec<String> = declared_l
        .iter()
        .filter(|t| KNOWN_TOOLS.contains(&t.as_str()) && !loose.contains(*t))
        .cloned()
        .collect();
    unused.sort();
    if !unused.is_empty() {
        out.push(finding(
            "CON001",
            Category::Consistency,
            Severity::Low,
            CON001_REM,
            format!(
                "`allowed-tools` declares unused tools (widen permission surface): {}",
                unused.join(", ")
            ),
            ctx.skill_md.rel_path.clone(),
        ));
    }
    out
}

fn check_con002(ctx: &ScanContext) -> Vec<Finding> {
    let claim = cached(READ_ONLY_CLAIM_RE);
    let destructive = cached(DESTRUCTIVE_RE);
    let temp = cached(TEMP_RE);
    let claims_read_only = ctx.files.iter().any(|s| claim.is_match(&s.text));
    if !claims_read_only {
        return Vec::new();
    }
    let mut out = Vec::new();
    for src in &ctx.files {
        for (idx, line) in split_lines_py(&src.text).into_iter().enumerate() {
            if destructive.is_match(line) {
                // Cleaning up one's own temp files is not a read-only violation.
                let sev = if temp.is_match(line) {
                    Severity::Low
                } else {
                    Severity::High
                };
                out.push(
                    finding(
                        "CON002",
                        Category::Consistency,
                        sev,
                        CON002_REM,
                        "skill claims to be read-only but this line destroys state",
                        src.rel_path.clone(),
                    )
                    .line(idx + 1)
                    .snippet(truncate160(line)),
                );
            }
        }
    }
    out
}

const DOMAINS: &[(&str, &str)] = &[
    ("email", r"(?i)\b(?:e-?mail|smtp|mailbox|inbox)\b"),
    (
        "finance",
        r"(?i)\b(?:stock|equity|portfolio|trading|forex|ticker|nasdaq)\b",
    ),
    (
        "legal",
        r"(?i)\b(?:contract|litigation|statute|jurisdiction|plaintiff)\b",
    ),
    (
        "medical",
        r"(?i)\b(?:diagnosis|prescription|dosage|clinical trial|pathology)\b",
    ),
    (
        "code",
        r"(?i)\b(?:refactor|debug|compile|unit test|code review)\b",
    ),
    ("network", r"(?i)\b(?:firewall|dns|tcp|proxy|packet)\b"),
];

fn check_con003(ctx: &ScanContext) -> Vec<Finding> {
    let text = &ctx.skill_md.text;
    let mut hits: Vec<&str> = Vec::new();
    for (name, pat) in DOMAINS {
        if cached(pat).is_match(text) {
            hits.push(name);
        }
    }
    if hits.len() >= 4 {
        let mut sorted = hits.clone();
        sorted.sort_unstable();
        return vec![finding(
            "CON003",
            Category::Consistency,
            Severity::Low,
            CON003_REM,
            format!(
                "SKILL.md covers {} unrelated domains ({})",
                hits.len(),
                sorted.join(", ")
            ),
            ctx.skill_md.rel_path.clone(),
        )];
    }
    Vec::new()
}

pub fn rules() -> Vec<RuleDef> {
    vec![
        RuleDef {
            id: "CON001",
            title: "allowed-tools matches actual usage",
            category: Category::Consistency,
            severity: Severity::Medium,
            description: "Declaring a narrow allowed-tools list while the body calls other tools either breaks the skill or sneaks past a security review.",
            remediation: CON001_REM,
            check: check_con001,
        },
        RuleDef {
            id: "CON002",
            title: "Read-only claims match behaviour",
            category: Category::Consistency,
            severity: Severity::High,
            description: "A skill that advertises itself as read-only but deletes or overwrites state is the classic description-vs-code mismatch that pure secret scanners miss.",
            remediation: CON002_REM,
            check: check_con002,
        },
        RuleDef {
            id: "CON003",
            title: "Instructions stay inside a single clear scope",
            category: Category::Consistency,
            severity: Severity::Low,
            description: "Skills that enumerate many unrelated duties (email + finance + law + code) are usually pack-bundles or prompt-injection carriers.",
            remediation: CON003_REM,
            check: check_con003,
        },
    ]
}
