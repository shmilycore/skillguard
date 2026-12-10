//! Render scan results as text, JSON or Markdown.

use crate::models::{ScanResult, Severity, SkillResult};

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

pub fn render(result: &ScanResult, fmt: &str, color: Option<bool>) -> String {
    match fmt.to_ascii_lowercase().as_str() {
        "json" => render_json(result),
        "md" | "markdown" => render_markdown(result),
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
            "No skills found (no SKILL.md under the target path).",
            DIM,
            usec,
        ));
        return lines.join("\n");
    }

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
    let header = format!(
        "{}  [{} \u{b7} {}/100]",
        skill.skill_name, skill.grade, skill.score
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
        lines.push("| Severity | Rule | Message | Location |".to_string());
        lines.push("|---|---|---|---|".to_string());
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
            lines.push(format!(
                "| {} | `{}` | {} | {} |",
                f.severity.as_str(),
                f.rule_id,
                msg,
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
