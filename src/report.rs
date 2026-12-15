//! Render scan results as text, JSON, Markdown or HTML.

use crate::models::{ScanResult, Severity, SkillResult};
use crate::scanner::grade_for;

const SEV_COLOR: &[(Severity, &str)] = &[
    (Severity::Critical, "\u{1b}[95m"),
    (Severity::High, "\u{1b}[91m"),
    (Severity::Medium, "\u{1b}[93m"),
    (Severity::Low, "\u{1b}[94m"),
    (Severity::Info, "\u{1b}[90m"),
];
const RESET: &str = "\u{1b}[0m";
const BOLD: &str = "\u{1b}[1m";
const DIM: &str = "\u{1b}[2m";
const GREEN: &str = "\u{1b}[92m";
const YELLOW: &str = "\u{1b}[93m";
const RED: &str = "\u{1b}[91m";

fn sev_color(sev: Severity) -> &'static str {
    SEV_COLOR
        .iter()
        .find(|(s, _)| *s == sev)
        .map(|(_, c)| *c)
        .unwrap_or("")
}

fn use_color(force: Option<bool>) -> bool {
    if let Some(f) = force {
        return f;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var_os("FORCE_COLOR").is_some() {
        return true;
    }
    false
}

fn c(text: &str, code: &str, enabled: bool) -> String {
    if enabled {
        format!("{code}{text}{RESET}")
    } else {
        text.to_string()
    }
}

pub fn render(
    result: &ScanResult,
    fmt: &str,
    color: Option<bool>,
    compare: Option<&CompareReport>,
) -> String {
    match fmt.to_ascii_lowercase().as_str() {
        "json" => render_json(result),
        "md" | "markdown" => render_markdown(result),
        "html" | "htm" => render_html(result, compare),
        _ => render_text(result, color),
    }
}

// ---------------------------------------------------------------------------
// JSON (hand-rolled to match the reference `json.dumps(indent=2,
// ensure_ascii=False)` output)
// ---------------------------------------------------------------------------

pub fn render_json(result: &ScanResult) -> String {
    let mut out = String::new();
    write_scan_result(&mut out, result, 0);
    out
}

fn indent(out: &mut String, level: usize) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_scan_result(out: &mut String, result: &ScanResult, level: usize) {
    out.push_str("{\n");
    let lvl = level + 1;
    indent(out, lvl);
    out.push_str("\"tool\": \"skillguard\",\n");
    indent(out, lvl);
    out.push_str("\"tool_version\": ");
    json_str(out, &result.tool_version);
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"target\": ");
    json_str(out, &result.target);
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str(&format!("\"skill_count\": {},\n", result.skills.len()));
    indent(out, lvl);
    out.push_str("\"skills\": ");
    if result.skills.is_empty() {
        out.push_str("[]");
    } else {
        out.push_str("[\n");
        for (i, skill) in result.skills.iter().enumerate() {
            write_skill(out, skill, lvl + 1);
            if i + 1 < result.skills.len() {
                out.push(',');
            }
            out.push('\n');
        }
        indent(out, lvl);
        out.push(']');
    }
    out.push_str(",\n");
    // Traffic-light verdict + plain headline for non-developer consumers.
    let all: Vec<crate::models::Finding> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter().cloned())
        .collect();
    let verdict = crate::plain::Verdict::from_findings(&all);
    indent(out, lvl);
    out.push_str("\"verdict\": {\n");
    indent(out, lvl + 1);
    out.push_str(&format!("\"level\": \"{}\",\n", verdict.level.as_str()));
    indent(out, lvl + 1);
    out.push_str("\"headline\": ");
    json_str(out, &verdict.headline);
    out.push_str(",\n");
    indent(out, lvl + 1);
    out.push_str(&format!(
        "\"watch_index\": {}\n",
        match verdict.watch_index {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        }
    ));
    indent(out, lvl);
    out.push_str("},\n");
    indent(out, lvl);
    out.push_str("\"totals\": {\n");
    let l2 = lvl + 1;
    indent(out, l2);
    out.push_str(&format!("\"findings\": {},\n", result.total_findings()));
    indent(out, l2);
    out.push_str(&format!(
        "\"critical\": {},\n",
        result.total_count(Severity::Critical)
    ));
    indent(out, l2);
    out.push_str(&format!(
        "\"high\": {},\n",
        result.total_count(Severity::High)
    ));
    indent(out, l2);
    out.push_str(&format!(
        "\"medium\": {},\n",
        result.total_count(Severity::Medium)
    ));
    indent(out, l2);
    out.push_str(&format!(
        "\"low\": {},\n",
        result.total_count(Severity::Low)
    ));
    indent(out, l2);
    out.push_str(&format!(
        "\"info\": {},\n",
        result.total_count(Severity::Info)
    ));
    indent(out, l2);
    out.push_str(&format!("\"worst_score\": {},\n", result.worst_score()));
    indent(out, l2);
    out.push_str(&format!(
        "\"baselined\": {},\n",
        result
            .skills
            .iter()
            .flat_map(|s| s.findings.iter())
            .filter(|f| f.baselined)
            .count()
    ));
    indent(out, l2);
    out.push_str(&format!(
        "\"new\": {}\n",
        result
            .skills
            .iter()
            .flat_map(|s| s.findings.iter())
            .filter(|f| !f.baselined)
            .count()
    ));
    indent(out, lvl);
    out.push_str("}\n");
    indent(out, level);
    out.push('}');
}

fn write_skill(out: &mut String, skill: &SkillResult, level: usize) {
    indent(out, level);
    out.push_str("{\n");
    let lvl = level + 1;
    indent(out, lvl);
    out.push_str("\"skill_path\": ");
    json_str(out, &skill.skill_path);
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"skill_name\": ");
    json_str(out, &skill.skill_name);
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str(&format!("\"kind\": \"{}\",\n", skill.kind.as_str()));
    indent(out, lvl);
    out.push_str(&format!("\"score\": {},\n", skill.score));
    indent(out, lvl);
    out.push_str("\"grade\": ");
    json_str(out, &skill.grade);
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"error\": ");
    match &skill.error {
        Some(e) => json_str(out, e),
        None => out.push_str("null"),
    }
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"files_scanned\": ");
    if skill.files_scanned.is_empty() {
        out.push_str("[]");
    } else {
        out.push_str("[\n");
        for (i, f) in skill.files_scanned.iter().enumerate() {
            indent(out, lvl + 1);
            json_str(out, f);
            if i + 1 < skill.files_scanned.len() {
                out.push(',');
            }
            out.push('\n');
        }
        indent(out, lvl);
        out.push(']');
    }
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"findings\": ");
    if skill.findings.is_empty() {
        out.push_str("[]");
    } else {
        out.push_str("[\n");
        for (i, f) in skill.findings.iter().enumerate() {
            indent(out, lvl + 1);
            out.push_str("{\n");
            let fl = lvl + 2;
            indent(out, fl);
            out.push_str("\"rule_id\": ");
            json_str(out, &f.rule_id);
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"severity\": ");
            json_str(out, f.severity.as_str());
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"category\": ");
            json_str(out, f.category.as_str());
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"message\": ");
            json_str(out, &f.message);
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"plain\": ");
            json_str(out, crate::plain::explain(&f.rule_id, f.category));
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"file\": ");
            json_str(out, &f.file);
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"line\": ");
            match f.line {
                Some(n) => out.push_str(&n.to_string()),
                None => out.push_str("null"),
            }
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"snippet\": ");
            match &f.snippet {
                Some(s) => json_str(out, s),
                None => out.push_str("null"),
            }
            out.push_str(",\n");
            indent(out, fl);
            out.push_str("\"remediation\": ");
            match &f.remediation {
                Some(r) => json_str(out, r),
                None => out.push_str("null"),
            }
            out.push_str(",\n");
            indent(out, fl);
            out.push_str(&format!("\"baselined\": {}\n", f.baselined));
            indent(out, lvl + 1);
            out.push('}');
            if i + 1 < skill.findings.len() {
                out.push(',');
            }
            out.push('\n');
        }
        indent(out, lvl);
        out.push(']');
    }
    out.push_str(",\n");
    indent(out, lvl);
    out.push_str("\"summary\": {\n");
    let (total, crit, high, med, low, info) = skill.summary_counts();
    let sl = lvl + 1;
    indent(out, sl);
    out.push_str(&format!("\"total\": {total},\n"));
    indent(out, sl);
    out.push_str(&format!("\"critical\": {crit},\n"));
    indent(out, sl);
    out.push_str(&format!("\"high\": {high},\n"));
    indent(out, sl);
    out.push_str(&format!("\"medium\": {med},\n"));
    indent(out, sl);
    out.push_str(&format!("\"low\": {low},\n"));
    indent(out, sl);
    out.push_str(&format!("\"info\": {info}\n"));
    indent(out, lvl);
    out.push_str("}\n");
    indent(out, level);
    out.push('}');
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

pub fn render_text(result: &ScanResult, color: Option<bool>) -> String {
    let usec = use_color(color);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "{}  \u{2014}  agent skill audit",
        c(&format!("skillguard {}", result.tool_version), BOLD, usec)
    ));
    lines.push(c(&format!("target: {}", result.target), DIM, usec));
    lines.push(String::new());

    if result.skills.is_empty() {
        lines.push(c(
            "No skills found (no SKILL.md packages or standalone skill files under the target path).",
            DIM,
            usec,
        ));
        return lines.join("\n");
    }

    // Traffic-light verdict first: the one line a normal user reads.
    let verdict = crate::plain::Verdict::from_findings(
        &result
            .skills
            .iter()
            .flat_map(|s| s.findings.iter().cloned())
            .collect::<Vec<_>>(),
    );
    let v_color = match verdict.level {
        crate::plain::VerdictLevel::Green => GREEN,
        crate::plain::VerdictLevel::Yellow => YELLOW,
        crate::plain::VerdictLevel::Red => RED,
    };
    lines.push(c(&verdict.headline, &format!("{BOLD}{v_color}"), usec));
    lines.push(String::new());

    for skill in &result.skills {
        lines.extend(render_skill(skill, usec));
        lines.push(String::new());
    }

    lines.push(c(&"\u{2500}".repeat(56), DIM, usec));
    lines.push(format!(
        "skills: {}   findings: {}   critical: {}  high: {}  medium: {}  low: {}",
        result.skills.len(),
        result.total_findings(),
        result.total_count(Severity::Critical),
        result.total_count(Severity::High),
        result.total_count(Severity::Medium),
        result.total_count(Severity::Low),
    ));
    let baselined = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter())
        .filter(|f| f.baselined)
        .count();
    if baselined > 0 {
        lines.push(format!(
            "new: {}   baselined: {} (ignored by the CI gate)",
            result.total_findings() - baselined,
            baselined
        ));
    }
    lines.join("\n")
}

fn render_skill(skill: &SkillResult, usec: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let grade_color = if skill.score >= 80 {
        GREEN
    } else if skill.score < 60 {
        RED
    } else {
        ""
    };
    let kind_tag = if skill.kind == crate::models::SkillKind::Standalone {
        " (standalone)"
    } else {
        ""
    };
    let header = format!(
        "{}{}  [{} \u{b7} {}/100]",
        skill.skill_name, kind_tag, skill.grade, skill.score
    );
    let code = if grade_color.is_empty() {
        BOLD.to_string()
    } else {
        format!("{BOLD}{grade_color}")
    };
    lines.push(c(&header, &code, usec));
    lines.push(c(&format!("  path: {}", skill.skill_path), DIM, usec));
    lines.push(c(
        &format!("  files scanned: {}", skill.files_scanned.len()),
        DIM,
        usec,
    ));
    if let Some(err) = &skill.error {
        lines.push(c(&format!("  error: {err}"), RED, usec));
    }
    if skill.findings.is_empty() {
        lines.push(c("  \u{2713} no findings", GREEN, usec));
        return lines;
    }
    for f in &skill.findings {
        let sev = f.severity.as_str().to_uppercase();
        // Width 9: `CRITICAL` is 8 chars and needs a separating gap (bug fix
        // vs. the old ljust(8) which glued the rule id to the severity).
        let loc = match f.line {
            Some(n) => format!("{}:{}", f.file, n),
            None => f.file.clone(),
        };
        lines.push(format!(
            "  {}{}  {}{}",
            c(&format!("{sev:<9}"), sev_color(f.severity), usec),
            c(&f.rule_id, DIM, usec),
            f.message,
            if f.baselined { " [baselined]" } else { "" }
        ));
        lines.push(c(&format!("          at {loc}"), DIM, usec));
        if let Some(sn) = &f.snippet {
            lines.push(c(&format!("          \u{2502} {sn}"), DIM, usec));
        }
        lines.push(c(
            &format!(
                "          \u{2514} \u{4eba}\u{8bdd}: {}",
                crate::plain::explain(&f.rule_id, f.category)
            ),
            DIM,
            usec,
        ));
        if let Some(rem) = &f.remediation {
            lines.push(c(&format!("          \u{2514} fix: {rem}"), DIM, usec));
        }
    }
    lines
}

// ---------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------

pub fn render_markdown(result: &ScanResult) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# skillguard report".to_string());
    lines.push(String::new());
    lines.push(format!("- **Target:** `{}`", result.target));
    lines.push(format!("- **Tool version:** {}", result.tool_version));
    lines.push(format!("- **Skills scanned:** {}", result.skills.len()));
    lines.push(format!(
        "- **Findings:** {} (critical {}, high {}, medium {}, low {})",
        result.total_findings(),
        result.total_count(Severity::Critical),
        result.total_count(Severity::High),
        result.total_count(Severity::Medium),
        result.total_count(Severity::Low),
    ));
    let all_findings: Vec<crate::models::Finding> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter().cloned())
        .collect();
    let verdict = crate::plain::Verdict::from_findings(&all_findings);
    lines.push(format!("- **Verdict:** {}", verdict.headline));
    lines.push(String::new());

    for skill in &result.skills {
        lines.push(format!(
            "## {} \u{2014} grade {} ({}/100)",
            skill.skill_name, skill.grade, skill.score
        ));
        lines.push(String::new());
        lines.push(format!("- Path: `{}`", skill.skill_path));
        lines.push(format!("- Files scanned: {}", skill.files_scanned.len()));
        if let Some(err) = &skill.error {
            lines.push(format!("- Error: {err}"));
        }
        lines.push(String::new());
        if skill.findings.is_empty() {
            lines.push("No findings. \u{2705}".to_string());
            lines.push(String::new());
            continue;
        }
        lines.push("| Severity | Rule | Message | Plain language | Location |".to_string());
        lines.push("|---|---|---|---|---|".to_string());
        for f in &skill.findings {
            let loc = match f.line {
                Some(n) => format!("`{}` line {n}", f.file),
                None => format!("`{}`", f.file),
            };
            let msg = f.message.replace('|', "\\|");
            let msg = if f.baselined {
                format!("{msg} *(baselined)*")
            } else {
                msg
            };
            let plain = crate::plain::explain(&f.rule_id, f.category).replace('|', "\\|");
            lines.push(format!(
                "| {} | `{}` | {} | {} | {} |",
                f.severity.as_str(),
                f.rule_id,
                msg,
                plain,
                loc
            ));
        }
        lines.push(String::new());
        lines.push("### Remediation".to_string());
        lines.push(String::new());
        let mut seen: Vec<&str> = Vec::new();
        for f in &skill.findings {
            if let Some(rem) = &f.remediation {
                if !seen.contains(&f.rule_id.as_str()) {
                    seen.push(&f.rule_id);
                    let first = rem.lines().next().unwrap_or("");
                    lines.push(format!("- **{}** \u{2014} {}", f.rule_id, first));
                }
            }
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// HTML — an editorial "audit report" for non-developers.
//
// Design direction: warm paper stock, Fraunces + Noto Serif SC display over
// hairline rules, one oversized score numeral as the memory hook, semantic
// severity colours always paired with text labels. Self-contained: inline
// CSS + Google Fonts with solid local fallbacks, no JS required.
// ---------------------------------------------------------------------------

/// One skill's snapshot taken from a previous JSON report (for trends).
#[derive(Debug, Clone)]
pub struct CompareSkill {
    pub name: String,
    pub score: i64,
    pub grade: String,
    pub findings: i64,
}

/// Extracted highlights of a previous `--format json` report.
#[derive(Debug, Clone)]
pub struct CompareReport {
    pub skills: Vec<CompareSkill>,
    pub findings: i64,
}

/// Parse a previous JSON report (as produced by `--format json`).
pub fn parse_compare(text: &str) -> Result<CompareReport, String> {
    let root = crate::json::parse(text)?;
    let skills_json = root
        .get("skills")
        .and_then(|v| v.as_array())
        .ok_or("compare report: missing `skills` array")?;
    let mut skills = Vec::new();
    for s in skills_json {
        let name = s.str_field("skill_name").unwrap_or_default();
        let score = s.int_field("score").unwrap_or(0);
        let grade = s.str_field("grade").unwrap_or_default();
        let findings = s
            .get("findings")
            .and_then(|v| v.as_array())
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        skills.push(CompareSkill {
            name,
            score,
            grade,
            findings,
        });
    }
    let findings = root
        .get("totals")
        .and_then(|t| t.int_field("findings"))
        .unwrap_or_else(|| skills.iter().map(|s| s.findings).sum());
    Ok(CompareReport { skills, findings })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn grade_word(grade: &str) -> &'static str {
    match grade {
        "A" => "优秀",
        "B" => "良好",
        "C" => "一般",
        "D" => "需改进",
        _ => "不合格",
    }
}

fn sev_label(sev: Severity) -> &'static str {
    match sev {
        Severity::Critical => "严重",
        Severity::High => "高危",
        Severity::Medium => "中危",
        Severity::Low => "低危",
        Severity::Info => "提示",
    }
}

fn sev_class(sev: Severity) -> &'static str {
    match sev {
        Severity::Critical => "sev-critical",
        Severity::High => "sev-high",
        Severity::Medium => "sev-medium",
        Severity::Low => "sev-low",
        Severity::Info => "sev-info",
    }
}

pub fn render_html(result: &ScanResult, compare: Option<&CompareReport>) -> String {
    let total_findings = result.total_findings();
    let crit = result.total_count(Severity::Critical);
    let high = result.total_count(Severity::High);
    let med = result.total_count(Severity::Medium);
    let low = result.total_count(Severity::Low);
    let worst = result.worst_score();
    let baselined = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter())
        .filter(|f| f.baselined)
        .count();
    let new_findings = total_findings - baselined;

    let mut s = String::with_capacity(24 * 1024);
    s.push_str("<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n");
    s.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    s.push_str("<title>技能包安全审计报告 · skillguard</title>\n");
    s.push_str("<link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\n");
    s.push_str("<link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n");
    s.push_str("<link href=\"https://fonts.googleapis.com/css2?family=Fraunces:opsz,wght@9..144,400;9..144,600;9..144,900&family=Noto+Serif+SC:wght@600;900&family=IBM+Plex+Sans:wght@400;500;600&family=Noto+Sans+SC:wght@400;500&display=swap\" rel=\"stylesheet\">\n");
    s.push_str(HTML_STYLE);
    s.push_str("</head>\n<body>\n<div class=\"grain\" aria-hidden=\"true\"></div>\n");

    // ---- masthead (asymmetric: oversized title hanging over a hairline) ----
    s.push_str("<header class=\"masthead reveal\">\n");
    s.push_str("<p class=\"kicker\">SKILLGUARD — AGENT SKILL AUDIT</p>\n");
    s.push_str("<h1>技能包<br>安全审计报告</h1>\n");
    s.push_str("<div class=\"rule\"></div>\n");
    s.push_str(&format!(
        "<p class=\"meta\">目标 <span class=\"path\">{}</span><span class=\"dot\">·</span>skillguard {}<span class=\"dot\">·</span>共 {} 个技能</p>\n",
        esc(&result.target),
        esc(&result.tool_version),
        result.skills.len()
    ));
    s.push_str("</header>\n<main>\n");

    // ---- traffic-light verdict: the one line a normal user reads first ----
    let all_findings: Vec<crate::models::Finding> = result
        .skills
        .iter()
        .flat_map(|s| s.findings.iter().cloned())
        .collect();
    let verdict = crate::plain::Verdict::from_findings(&all_findings);
    let vcls = match verdict.level {
        crate::plain::VerdictLevel::Green => "verdict-good",
        crate::plain::VerdictLevel::Yellow => "verdict-warn",
        crate::plain::VerdictLevel::Red => "verdict-bad",
    };
    s.push_str(&format!(
        "<section class=\"reveal\"><div class=\"verdict {vcls}\" role=\"status\">{}</div></section>\n",
        esc(&verdict.headline)
    ));

    // ---- 01 score card -----------------------------------------------------
    s.push_str("<section class=\"reveal\"><h2><span class=\"num\">01</span>评分卡</h2>\n");
    s.push_str("<div class=\"score-grid\">\n<div class=\"score-hero\">\n");
    s.push_str(&format!(
        "<div class=\"ring\" style=\"--pct:{}\" role=\"img\" aria-label=\"总评分 {} 分\"><div class=\"ring-inner\"><span class=\"score-num\">{}</span><span class=\"score-unit\">/100</span></div></div>\n",
        worst.max(0),
        worst,
        worst
    ));
    let worst_grade = grade_for(worst);
    s.push_str(&format!(
        "<p class=\"grade-line\">综合等级 <strong class=\"grade-letter\">{}</strong> · {}</p>\n",
        worst_grade,
        grade_word(&worst_grade)
    ));
    s.push_str("</div>\n<div class=\"skill-chips\">\n");
    for sk in &result.skills {
        let cls = if sk.score >= 80 {
            "chip-good"
        } else if sk.score < 60 {
            "chip-bad"
        } else {
            "chip-mid"
        };
        s.push_str(&format!(
            "<div class=\"chip {cls}\"><span class=\"chip-name\">{}</span><span class=\"chip-score\">{}</span><span class=\"chip-grade\">{} · {}</span></div>\n",
            esc(&sk.skill_name),
            sk.score,
            sk.grade,
            grade_word(&sk.grade)
        ));
    }
    s.push_str("</div>\n</div>\n");

    // severity bars — counts always accompanied by text labels
    s.push_str("<div class=\"sev-bars\">\n");
    let sev_data = [
        (Severity::Critical, crit),
        (Severity::High, high),
        (Severity::Medium, med),
        (Severity::Low, low),
    ];
    let max_count = sev_data.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);
    for (sev, count) in sev_data {
        let w = (count as f64 / max_count as f64 * 100.0).round() as i64;
        s.push_str(&format!(
            "<div class=\"sev-row\"><span class=\"sev-tag {}\">{}</span><div class=\"bar\"><i style=\"width:{}%\"></i></div><span class=\"sev-count\" aria-label=\"{} 个\">{}</span></div>\n",
            sev_class(sev),
            sev_label(sev),
            w,
            count,
            count
        ));
    }
    s.push_str("</div>\n");
    if baselined > 0 {
        s.push_str(&format!(
            "<p class=\"baseline-note\">其中 <strong>{new_findings}</strong> 个为本次新增，<strong>{baselined}</strong> 个为存量已记录问题（不计入 CI 门禁）。</p>\n"
        ));
    }
    s.push_str("</section>\n");

    // ---- 02 trend ----------------------------------------------------------
    s.push_str("<section class=\"reveal\"><h2><span class=\"num\">02</span>趋势对比</h2>\n");
    match compare {
        Some(prev) => {
            s.push_str(&format!(
                "<p class=\"trend-lead\">与上次报告相比：问题总数 <strong>{}</strong> → <strong>{}</strong> <span class=\"delta {}\">{}</span></p>\n",
                prev.findings,
                total_findings,
                delta_class(total_findings as i64 - prev.findings),
                delta_phrase(total_findings as i64 - prev.findings, "个问题")
            ));
            s.push_str("<table class=\"trend-table\"><thead><tr><th>技能</th><th>上次</th><th>本次</th><th>评分变化</th><th>问题数</th></tr></thead><tbody>\n");
            for sk in &result.skills {
                let old = prev.skills.iter().find(|p| p.name == sk.skill_name);
                match old {
                    Some(p) => {
                        let dscore = sk.score as i64 - p.score;
                        let dfind = sk.findings.len() as i64 - p.findings;
                        s.push_str(&format!(
                        "<tr><td class=\"t-name\">{}</td><td class=\"t-old\">{} 分 · {}</td><td class=\"t-new\">{} 分 · {}</td><td><span class=\"delta {}\">{}</span></td><td><span class=\"delta {}\">{}</span></td></tr>\n",
                        esc(&sk.skill_name),
                        p.score, esc(&p.grade),
                        sk.score, esc(&sk.grade),
                        delta_class(dscore), delta_phrase(dscore, "分"),
                        delta_class(-dfind), delta_phrase(dfind, "个")
                    ));
                    }
                    None => {
                        s.push_str(&format!(
                            "<tr><td class=\"t-name\">{}</td><td class=\"t-old\">—</td><td class=\"t-new\">{} 分 · {}</td><td><span class=\"delta delta-new\">新技能</span></td><td>{} 个</td></tr>\n",
                            esc(&sk.skill_name),
                            sk.score,
                            esc(&sk.grade),
                            sk.findings.len()
                        ));
                    }
                }
            }
            s.push_str("</tbody></table>\n");
        }
        None => {
            s.push_str("<div class=\"hint\"><p>本次未提供上次报告，暂无趋势数据。生成方式：</p>\n");
            s.push_str("<pre><code># 本次扫描先留档\nskillguard scan ./skills --format json -o prev.json\n\n# 下次扫描带上对比\nskillguard scan ./skills --format html -o report.html --compare prev.json</code></pre></div>\n");
        }
    }
    s.push_str("</section>\n");

    // ---- 03 findings -------------------------------------------------------
    s.push_str("<section class=\"reveal\"><h2><span class=\"num\">03</span>问题清单</h2>\n");
    if result.skills.is_empty() {
        s.push_str("<p class=\"empty\">未发现技能（目标路径下没有 SKILL.md 技能包，也没有独立技能文件）。</p>\n");
    }
    for sk in &result.skills {
        let kind_chip = if sk.kind == crate::models::SkillKind::Standalone {
            "<span class=\"kind-tag\">独立技能</span>"
        } else {
            ""
        };
        s.push_str(&format!(
            "<article class=\"skill-report\"><h3>{}<span class=\"h3-meta\">{}{} 分 · 等级 {}</span></h3>\n",
            esc(&sk.skill_name),
            kind_chip,
            sk.score,
            sk.grade
        ));
        if let Some(err) = &sk.error {
            s.push_str(&format!("<p class=\"skill-error\">{}</p>\n", esc(err)));
        }
        if sk.findings.is_empty() {
            s.push_str("<p class=\"clean\">✓ 未发现问题</p>\n");
        } else {
            s.push_str("<ol class=\"findings\">\n");
            for f in &sk.findings {
                s.push_str("<li class=\"finding\">\n");
                s.push_str(&format!(
                    "<div class=\"finding-head\"><span class=\"sev-tag {}\">{}</span><code class=\"rule-id\">{}</code>{}</div>\n",
                    sev_class(f.severity),
                    sev_label(f.severity),
                    esc(&f.rule_id),
                    if f.baselined { "<span class=\"pill-old\">存量</span>" } else { "" }
                ));
                s.push_str(&format!(
                    "<p class=\"finding-msg\">{}</p>\n",
                    esc(&f.message)
                ));
                s.push_str(&format!(
                    "<p class=\"finding-plain\">白话：{}</p>\n",
                    esc(crate::plain::explain(&f.rule_id, f.category))
                ));
                let loc = match f.line {
                    Some(n) => format!("{}:{n}", f.file),
                    None => f.file.clone(),
                };
                s.push_str(&format!("<p class=\"finding-loc\">{}</p>\n", esc(&loc)));
                if let Some(rem) = &f.remediation {
                    s.push_str(&format!(
                        "<p class=\"finding-fix\"><span>修复建议</span>{}</p>\n",
                        esc(rem.lines().next().unwrap_or(""))
                    ));
                }
                s.push_str("</li>\n");
            }
            s.push_str("</ol>\n");
        }
        s.push_str("</article>\n");
    }
    s.push_str("</section>\n</main>\n");

    // ---- footer ------------------------------------------------------------
    s.push_str(&format!(
        "<footer class=\"reveal\"><div class=\"rule\"></div><p>由 skillguard {} 生成 · 报告自包含，可离线打开与转发 · 输出为确定性结果，不含生成时间戳</p></footer>\n",
        esc(&result.tool_version)
    ));
    s.push_str("</body>\n</html>\n");
    s
}

fn delta_class(d: i64) -> &'static str {
    if d > 0 {
        "delta-up"
    } else if d < 0 {
        "delta-down"
    } else {
        "delta-flat"
    }
}

/// Human phrase for a change: `delta_phrase(-2, "个")` → "减少 2 个".
fn delta_phrase(d: i64, unit: &str) -> String {
    if d > 0 {
        format!("增加 {d} {unit}")
    } else if d < 0 {
        format!("减少 {} {unit}", -d)
    } else {
        "持平".to_string()
    }
}

const HTML_STYLE: &str = r#"
<style>
/* --- design tokens: warm paper editorial -------------------------------- */
:root{
  --color-bg:#f7f2ea; --color-surface:#fffdf8; --color-ink:#241d13;
  --color-muted:#6d5f4c; --color-accent:#c2410c; --color-border:rgba(36,29,19,.14);
  --sev-critical:#b91c1c; --sev-high:#c2410c; --sev-medium:#b45309;
  --sev-low:#1d4ed8; --sev-info:#6d5f4c;
  --serif:"Fraunces","Noto Serif SC","Songti SC","SimSun",serif;
  --sans:"IBM Plex Sans","Noto Sans SC","PingFang SC","Microsoft YaHei",sans-serif;
  --mono:"IBM Plex Mono","JetBrains Mono",Consolas,monospace;
  --radius:10px;
  --shadow-1:0 2px 8px rgba(36,29,19,.08);
  --shadow-2:0 8px 28px rgba(36,29,19,.12);
  --ease:cubic-bezier(.16,1,.3,1);
}
*{box-sizing:border-box}
html{background:var(--color-bg)}
body{
  margin:0 auto; max-width:920px; padding:clamp(20px,5vw,72px) clamp(16px,4vw,48px);
  color:var(--color-ink); font-family:var(--sans);
  font-size:16px; line-height:1.75; letter-spacing:.02em;
  -webkit-font-smoothing:antialiased;
}
/* paper grain atmosphere */
.grain{position:fixed;inset:0;pointer-events:none;z-index:9;opacity:.05;
  background-image:url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.8'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
  mix-blend-mode:multiply}

/* --- masthead: oversized serif over a hairline -------------------------- */
.kicker{font-family:var(--sans);font-size:12px;font-weight:600;letter-spacing:.28em;
  color:var(--color-accent);margin:0 0 18px}
h1{font-family:var(--serif);font-weight:900;font-size:clamp(44px,9vw,88px);
  line-height:1.02;letter-spacing:-.03em;margin:0}
.rule{height:1px;background:var(--color-border);margin:28px 0 16px}
.meta{color:var(--color-muted);font-size:14px;margin:0}
.meta .path{font-family:var(--mono);font-size:13px;color:var(--color-ink)}
.dot{margin:0 .6em;opacity:.5}
main{margin-top:clamp(36px,6vw,64px)}
section{margin-bottom:clamp(44px,7vw,80px)}
h2{font-family:var(--serif);font-size:clamp(26px,4vw,38px);font-weight:600;
  letter-spacing:-.02em;margin:0 0 22px;display:flex;align-items:baseline;gap:14px}
h2 .num{font-family:var(--serif);font-size:.55em;color:var(--color-accent);
  font-variant-numeric:tabular-nums;letter-spacing:.08em}

/* --- score card: the memory hook (oversized numeral in a ring) ---------- */
.score-grid{display:grid;grid-template-columns:minmax(220px,300px) 1fr;gap:clamp(20px,4vw,44px);align-items:center}
@media (max-width:640px){.score-grid{grid-template-columns:1fr}}
.score-hero{background:var(--color-surface);border:1px solid var(--color-border);
  border-radius:var(--radius);box-shadow:var(--shadow-2);padding:34px 28px;text-align:center;
  transform:rotate(-.6deg)} /* deliberate off-grid tilt */
.ring{--pct:0;width:196px;height:196px;margin:0 auto;border-radius:50%;
  background:conic-gradient(var(--color-accent) calc(var(--pct)*1%),var(--color-border) 0);
  display:grid;place-items:center;position:relative}
.ring-inner{width:170px;height:170px;border-radius:50%;background:var(--color-surface);
  display:flex;flex-direction:column;align-items:center;justify-content:center}
.score-num{font-family:var(--serif);font-weight:900;font-size:76px;line-height:.95;
  letter-spacing:-.04em;font-variant-numeric:tabular-nums}
.score-unit{font-family:var(--mono);font-size:13px;color:var(--color-muted)}
.grade-line{margin:18px 0 0;color:var(--color-muted);font-size:15px}
.grade-letter{font-family:var(--serif);font-size:28px;color:var(--color-ink);margin:0 2px}
.skill-chips{display:flex;flex-direction:column;gap:12px}
.chip{display:grid;grid-template-columns:1fr auto auto;gap:14px;align-items:baseline;
  background:var(--color-surface);border:1px solid var(--color-border);
  border-left:4px solid var(--color-muted);border-radius:6px;padding:14px 18px;
  transition:transform var(--ease) 160ms}
.chip:hover{transform:translateX(4px)}
.chip-good{border-left-color:#15803d}.chip-mid{border-left-color:var(--sev-medium)}.chip-bad{border-left-color:var(--sev-critical)}
.chip-name{font-weight:600}
.chip-score{font-family:var(--serif);font-size:26px;font-weight:600;font-variant-numeric:tabular-nums}
.chip-grade{color:var(--color-muted);font-size:13px}

/* severity bars: label + bar + number, never colour alone */
.sev-bars{margin-top:28px;display:flex;flex-direction:column;gap:10px}
.sev-row{display:grid;grid-template-columns:64px 1fr 44px;gap:14px;align-items:center}
.sev-tag{font-size:12px;font-weight:600;letter-spacing:.12em;padding:3px 8px;
  border-radius:3px;color:#fff;text-align:center}
.sev-critical{background:var(--sev-critical)}.sev-high{background:var(--sev-high)}
.sev-medium{background:var(--sev-medium)}.sev-low{background:var(--sev-low)}
.sev-info{background:var(--sev-info)}
.bar{height:12px;background:var(--color-border);border-radius:99px;overflow:hidden}
.bar i{display:block;height:100%;border-radius:99px;background:var(--color-ink);opacity:.75}
.sev-count{font-family:var(--mono);font-variant-numeric:tabular-nums;text-align:right}
.baseline-note{margin-top:18px;font-size:14px;color:var(--color-muted)}

/* --- trend -------------------------------------------------------------- */
.trend-lead{font-size:18px;margin:0 0 18px}
.trend-table{width:100%;border-collapse:collapse;background:var(--color-surface);
  border:1px solid var(--color-border);border-radius:var(--radius);overflow:hidden}
.trend-table th{font-size:12px;letter-spacing:.14em;color:var(--color-muted);
  text-align:left;font-weight:600;padding:12px 16px;border-bottom:1px solid var(--color-border)}
.trend-table td{padding:14px 16px;border-bottom:1px solid var(--color-border);font-size:15px}
.trend-table tr:last-child td{border-bottom:0}
.trend-table tbody tr{transition:background 160ms ease-out}
.trend-table tbody tr:hover{background:rgba(194,65,12,.05)}
.t-name{font-weight:600}
.t-old{color:var(--color-muted);font-variant-numeric:tabular-nums}
.t-new{font-variant-numeric:tabular-nums}
.delta{font-weight:600;padding:2px 10px;border-radius:99px;font-size:13px;white-space:nowrap}
.delta-up{background:rgba(185,28,28,.12);color:var(--sev-critical)}
.delta-down{background:rgba(21,128,61,.12);color:#15803d}
.delta-flat{background:var(--color-border);color:var(--color-muted)}
.delta-new{background:rgba(194,65,12,.12);color:var(--color-accent)}
.hint{background:var(--color-surface);border:1px dashed var(--color-border);
  border-radius:var(--radius);padding:22px 26px;color:var(--color-muted)}
.hint p{margin:0 0 12px}
.hint pre{margin:0;overflow-x:auto}
.hint code{font-family:var(--mono);font-size:13px;line-height:1.8;color:var(--color-ink)}

/* --- findings list (hanging severity tags, editorial) ------------------- */
.skill-report{margin:0 0 36px}
h3{font-family:var(--serif);font-size:22px;font-weight:600;margin:0 0 14px;
  padding-bottom:10px;border-bottom:1px solid var(--color-border);
  display:flex;justify-content:space-between;align-items:baseline;gap:12px}
.h3-meta{font-family:var(--sans);font-size:13px;color:var(--color-muted);font-weight:400}
.kind-tag{font-family:var(--sans);font-size:11px;font-weight:500;letter-spacing:.12em;color:var(--color-accent);border:1px solid var(--color-border);border-radius:99px;padding:1px 9px;margin-right:.8em}
.findings{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:12px}
.finding{background:var(--color-surface);border:1px solid var(--color-border);
  border-radius:8px;padding:16px 20px;transition:transform var(--ease) 160ms,box-shadow 160ms}
.finding:hover{transform:translateY(-2px);box-shadow:var(--shadow-1)}
.finding-head{display:flex;align-items:center;gap:10px;flex-wrap:wrap}
.rule-id{font-family:var(--mono);font-size:12px;background:var(--color-bg);
  padding:2px 8px;border-radius:4px}
.pill-old{font-size:11px;font-weight:600;letter-spacing:.1em;color:var(--color-muted);
  border:1px solid var(--color-border);border-radius:99px;padding:1px 9px}
.finding-msg{margin:10px 0 4px;font-size:15px}
.finding-plain{margin:2px 0 0;font-size:13px;color:var(--color-muted);line-height:1.65}
.finding-loc{margin:0;font-family:var(--mono);font-size:12px;color:var(--color-muted)}
.finding-fix{margin:10px 0 0;font-size:13.5px;color:var(--color-muted);
  padding-left:14px;border-left:2px solid var(--color-accent)}
.finding-fix span{font-weight:600;color:var(--color-accent);margin-right:.8em;letter-spacing:.08em}
.verdict{display:flex;align-items:center;gap:14px;border-radius:12px;padding:22px 26px;
  font-size:21px;font-weight:600;line-height:1.5;margin:0 0 8px}
.verdict-good{background:#e7f4ea;color:#14532d;border:1px solid #b7ddc2}
.verdict-warn{background:#faf3dd;color:#7a5c12;border:1px solid #e8d9a0}
.verdict-bad{background:#fbe9e5;color:#7f241b;border:1px solid #eec3bb}
.clean{color:#15803d;font-weight:600}
.empty{color:var(--color-muted)}
.skill-error{color:var(--sev-critical);font-weight:600}

footer{margin-top:24px;color:var(--color-muted);font-size:12.5px;letter-spacing:.04em}
footer p{margin:14px 0 0}

/* --- entrance sequence + graceful degradation --------------------------- */
.reveal{opacity:0;transform:translateY(22px)}
.reveal:nth-child(2){animation-delay:90ms}
.reveal:nth-child(3){animation-delay:180ms}
.reveal:nth-child(4){animation-delay:270ms}
.reveal{animation:rise .64s var(--ease) forwards}
@keyframes rise{to{opacity:1;transform:none}}
@media (prefers-reduced-motion:reduce){
  .reveal{opacity:1;transform:none;animation:none}
  .chip,.finding,.trend-table tbody tr{transition:none}
}
@media (prefers-reduced-motion:no-preference){
  .ring{animation:ring-in .8s var(--ease) both}
}
@keyframes ring-in{from{transform:rotate(-8deg);opacity:0}to{transform:none;opacity:1}}
/* focus visibility for keyboard users */
a:focus-visible{outline:2px solid var(--color-accent);outline-offset:2px}
</style>
"#;
