//! Structural / packaging rules for SKILL.md skills (SGR001-SGR006).

use regex::Regex;

use super::base::{finding, RuleDef, ScanContext};
use crate::models::{Category, Finding, Severity};

pub const MIN_DESC: usize = 30;
pub const MAX_DESC: usize = 1024;

const SGR001_REM: &str = "Create a SKILL.md with YAML frontmatter (name, description).";
const SGR002_REM: &str = "Add a frontmatter block:\n---\nname: my-skill\ndescription: what this skill does and when to use it\n---";
const SGR003_REM: &str = "Add the missing fields to the frontmatter block.";
const SGR004_REM: &str =
    "Write a description of at least 30 characters that covers purpose and trigger conditions.";
const SGR005_REM: &str = "Rename the folder or update `name:` so they match.";
const SGR006_REM: &str = "Document the workflow, constraints and output format.";

fn check_sgr001(ctx: &ScanContext) -> Vec<Finding> {
    if !ctx.skill_md.path.exists() {
        return vec![finding(
            "SGR001",
            Category::Structure,
            Severity::Critical,
            SGR001_REM,
            "SKILL.md not found in this skill directory",
            ctx.skill_dir.join("SKILL.md").to_string_lossy(),
        )];
    }
    Vec::new()
}

fn check_sgr002(ctx: &ScanContext) -> Vec<Finding> {
    let mut out = Vec::new();
    if ctx.frontmatter.is_empty() {
        out.push(
            finding(
                "SGR002",
                Category::Structure,
                Severity::High,
                SGR002_REM,
                "SKILL.md has no YAML frontmatter (or it failed to parse)",
                ctx.skill_md.rel_path.clone(),
            )
            .line(1),
        );
    }
    for warning in &ctx.parse_warnings {
        out.push(
            finding(
                "SGR002",
                Category::Structure,
                Severity::High,
                SGR002_REM,
                warning.clone(),
                ctx.skill_md.rel_path.clone(),
            )
            .line(1),
        );
    }
    out
}

fn check_sgr003(ctx: &ScanContext) -> Vec<Finding> {
    if ctx.frontmatter.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for key in ["name", "description"] {
        let missing = match ctx.frontmatter.get(key) {
            None => true,
            Some(v) => match v.as_str() {
                Some(s) => s.trim().is_empty(),
                None => false,
            },
        };
        if missing {
            out.push(
                finding(
                    "SGR003",
                    Category::Structure,
                    Severity::High,
                    SGR003_REM,
                    format!("required frontmatter field `{key}` is missing or empty"),
                    ctx.skill_md.rel_path.clone(),
                )
                .line(1),
            );
        }
    }
    out
}

fn check_sgr004(ctx: &ScanContext) -> Vec<Finding> {
    let desc = match ctx.frontmatter.get("description") {
        Some(v) => v,
        None => return Vec::new(),
    };
    let text = match desc.as_str() {
        Some(s) => s.trim(),
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    let n = text.chars().count();
    if n < MIN_DESC {
        out.push(
            finding(
                "SGR004",
                Category::Structure,
                Severity::Medium,
                SGR004_REM,
                format!(
                    "description is only {n} characters; agents use it for \
                     skill discovery and need more context"
                ),
                ctx.skill_md.rel_path.clone(),
            )
            .line(1),
        );
    }
    if n > MAX_DESC {
        out.push(
            finding(
                "SGR004",
                Category::Structure,
                Severity::Low,
                SGR004_REM,
                format!(
                    "description is {n} characters; very long descriptions \
                     waste context budget"
                ),
                ctx.skill_md.rel_path.clone(),
            )
            .line(1),
        );
    }
    let vague = [
        "todo",
        "tbd",
        "placeholder",
        "lorem ipsum",
        "\u{5f85}\u{8865}\u{5145}", // 待补充
        "\u{5360}\u{4f4d}",         // 占位
    ];
    let low = text.to_lowercase();
    if vague.iter().any(|v| low.contains(v)) {
        out.push(
            finding(
                "SGR004",
                Category::Structure,
                Severity::Low,
                SGR004_REM,
                "description looks like a placeholder",
                ctx.skill_md.rel_path.clone(),
            )
            .line(1),
        );
    }
    out
}

fn normalize_name(s: &str) -> String {
    let re = Regex::new(r"[^a-z0-9]+").unwrap();
    re.replace_all(&s.to_lowercase(), "-")
        .trim_matches('-')
        .to_string()
}

fn check_sgr005(ctx: &ScanContext) -> Vec<Finding> {
    let name = match ctx.frontmatter.get("name").and_then(|v| v.as_str()) {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return Vec::new(),
    };
    let folder = ctx
        .skill_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let normalized = normalize_name(name);
    let folder_norm = normalize_name(&folder);
    if !normalized.is_empty() && !folder_norm.is_empty() && normalized != folder_norm {
        return vec![finding(
            "SGR005",
            Category::Structure,
            Severity::Low,
            SGR005_REM,
            format!("frontmatter name `{name}` does not match directory `{folder}`"),
            ctx.skill_md.rel_path.clone(),
        )
        .line(1)];
    }
    Vec::new()
}

fn check_sgr006(ctx: &ScanContext) -> Vec<Finding> {
    let body = ctx.body.trim();
    if body.chars().count() < 40 {
        return vec![finding(
            "SGR006",
            Category::Structure,
            Severity::Medium,
            SGR006_REM,
            "SKILL.md body is nearly empty; agents cannot follow it",
            ctx.skill_md.rel_path.clone(),
        )];
    }
    Vec::new()
}

pub fn rules() -> Vec<RuleDef> {
    vec![
        RuleDef {
            id: "SGR001",
            title: "SKILL.md is missing",
            category: Category::Structure,
            severity: Severity::Critical,
            description: "A skill package must contain a SKILL.md manifest.",
            remediation: SGR001_REM,
            check: check_sgr001,
        },
        RuleDef {
            id: "SGR002",
            title: "YAML frontmatter is present and valid",
            category: Category::Structure,
            severity: Severity::High,
            description: "SKILL.md must start with a YAML frontmatter block.",
            remediation: SGR002_REM,
            check: check_sgr002,
        },
        RuleDef {
            id: "SGR003",
            title: "Required frontmatter fields exist",
            category: Category::Structure,
            severity: Severity::High,
            description: "name and description are required by the Agent Skills spec.",
            remediation: SGR003_REM,
            check: check_sgr003,
        },
        RuleDef {
            id: "SGR004",
            title: "Description is informative",
            category: Category::Structure,
            severity: Severity::Medium,
            description: "The description drives skill discovery. It should say what the skill does and when to use it.",
            remediation: SGR004_REM,
            check: check_sgr004,
        },
        RuleDef {
            id: "SGR005",
            title: "name matches the directory",
            category: Category::Structure,
            severity: Severity::Low,
            description: "Keeping the frontmatter name aligned with the folder avoids install clashes.",
            remediation: SGR005_REM,
            check: check_sgr005,
        },
        RuleDef {
            id: "SGR006",
            title: "SKILL.md body has real instructions",
            category: Category::Structure,
            severity: Severity::Medium,
            description: "A skill with an empty body cannot guide an agent.",
            remediation: SGR006_REM,
            check: check_sgr006,
        },
    ]
}
