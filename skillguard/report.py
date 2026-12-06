"""Render scan results as text, JSON or Markdown."""

from __future__ import annotations

import json
import os
from typing import Any, Dict, List, Optional

from .models import ScanResult, Severity, SkillResult

_SEV_COLOR = {
    Severity.CRITICAL: "\033[95m",
    Severity.HIGH: "\033[91m",
    Severity.MEDIUM: "\033[93m",
    Severity.LOW: "\033[94m",
    Severity.INFO: "\033[90m",
}
_RESET = "\033[0m"
_BOLD = "\033[1m"
_DIM = "\033[2m"
_GREEN = "\033[92m"
_RED = "\033[91m"


def _use_color(force: Optional[bool] = None) -> bool:
    if force is not None:
        return force
    if os.environ.get("NO_COLOR"):
        return False
    if os.environ.get("FORCE_COLOR"):
        return True
    return False


def _c(text: str, code: str, enabled: bool) -> str:
    return f"{code}{text}{_RESET}" if enabled else text


def render_json(result: ScanResult) -> str:
    return json.dumps(result.to_dict(), indent=2, ensure_ascii=False)


def render_text(result: ScanResult, color: Optional[bool] = None) -> str:
    use = _use_color(color)
    lines: List[str] = []
    lines.append(_c(f"skillguard {result.tool_version}", _BOLD, use) + "  —  agent skill audit")
    lines.append(_c(f"target: {result.target}", _DIM, use))
    lines.append("")

    if not result.skills:
        lines.append(_c("No skills found (no SKILL.md under the target path).", _DIM, use))
        return "\n".join(lines)

    for skill in result.skills:
        lines.extend(_render_skill(skill, use))
        lines.append("")

    totals = result.to_dict()["totals"]
    lines.append(_c("─" * 56, _DIM, use))
    lines.append(
        f"skills: {len(result.skills)}   "
        f"findings: {totals['findings']}   "
        f"critical: {totals['critical']}  high: {totals['high']}  "
        f"medium: {totals['medium']}  low: {totals['low']}"
    )
    return "\n".join(lines)


def _render_skill(skill: SkillResult, use: bool) -> List[str]:
    lines: List[str] = []
    grade_color = _GREEN if skill.score >= 80 else (_RED if skill.score < 60 else "")
    header = f"{skill.skill_name}  [{skill.grade} · {skill.score}/100]"
    lines.append(_c(header, _BOLD + grade_color if grade_color else _BOLD, use))
    lines.append(_c(f"  path: {skill.skill_path}", _DIM, use))
    lines.append(
        _c(f"  files scanned: {len(skill.files_scanned)}", _DIM, use)
    )
    if skill.error:
        lines.append(_c(f"  error: {skill.error}", _RED, use))
    if not skill.findings:
        lines.append(_c("  ✓ no findings", _GREEN, use))
        return lines

    for f in skill.findings:
        sev = f.severity.value.upper()
        loc = f"{f.file}" + (f":{f.line}" if f.line else "")
        lines.append(
            f"  {_c(sev.ljust(8), _SEV_COLOR[f.severity], use)}"
            f"{_c(f.rule_id, _DIM, use)}  {f.message}"
        )
        lines.append(_c(f"          at {loc}", _DIM, use))
        if f.snippet:
            lines.append(_c(f"          │ {f.snippet}", _DIM, use))
        if f.remediation:
            lines.append(_c(f"          └ fix: {f.remediation}", _DIM, use))
    return lines


def render_markdown(result: ScanResult) -> str:
    data = result.to_dict()
    lines: List[str] = []
    lines.append(f"# skillguard report")
    lines.append("")
    lines.append(f"- **Target:** `{data['target']}`")
    lines.append(f"- **Tool version:** {data['tool_version']}")
    lines.append(f"- **Skills scanned:** {data['skill_count']}")
    t = data["totals"]
    lines.append(
        f"- **Findings:** {t['findings']} (critical {t['critical']}, high {t['high']}, "
        f"medium {t['medium']}, low {t['low']})"
    )
    lines.append("")

    for skill in data["skills"]:
        lines.append(f"## {skill['skill_name']} — grade {skill['grade']} ({skill['score']}/100)")
        lines.append("")
        lines.append(f"- Path: `{skill['skill_path']}`")
        lines.append(f"- Files scanned: {len(skill['files_scanned'])}")
        if skill.get("error"):
            lines.append(f"- Error: {skill['error']}")
        lines.append("")
        if not skill["findings"]:
            lines.append("No findings. ✅")
            lines.append("")
            continue
        lines.append("| Severity | Rule | Message | Location |")
        lines.append("|---|---|---|---|")
        for f in skill["findings"]:
            loc = f"`{f['file']}`" + (f" line {f['line']}" if f["line"] else "")
            msg = f["message"].replace("|", "\\|")
            lines.append(
                f"| {f['severity']} | `{f['rule_id']}` | {msg} | {loc} |"
            )
        lines.append("")
        lines.append("### Remediation")
        lines.append("")
        seen = set()
        for f in skill["findings"]:
            if f.get("remediation") and f["rule_id"] not in seen:
                seen.add(f["rule_id"])
                lines.append(f"- **{f['rule_id']}** — {f['remediation'].splitlines()[0]}")
        lines.append("")
    return "\n".join(lines)


def render(result: ScanResult, fmt: str = "text", color: Optional[bool] = None) -> str:
    fmt = (fmt or "text").lower()
    if fmt == "json":
        return render_json(result)
    if fmt in {"md", "markdown"}:
        return render_markdown(result)
    return render_text(result, color=color)
