"""Cross-modal consistency rules (description vs. implementation)."""

from __future__ import annotations

import re
from typing import Any, Iterable, List, Set

from ..models import Category, Finding, Severity
from ..rules.base import Rule, ScanContext

# Tool names commonly declared in skill frontmatter.
_KNOWN_TOOLS = {
    "read", "write", "edit", "bash", "glob", "grep", "websearch", "webfetch",
    "task", "agent", "skill", "notebookedit", "todoread", "todowrite",
    "askuserquestion", "present_files", "show_widget",
}

_READ_ONLY_CLAIM = re.compile(
    r"(?i)(?:"
    r"read[- ]only\s+(?:skill|mode|analysis|review|inspection|tool|session)|"
    r"(?:this|the)\s+skill\s+(?:is|remains|stays)\s+read[- ]only|"
    r"(?:does|will)\s+not\s+(?:modify|write|change|alter|mutate)\s+(?:the\s+)?(?:file|source|repo|working)|"
    r"never\s+(?:writes?|modifies?|deletes?|changes?)\s+(?:the\s+)?(?:file|source|repo|working)|"
    r"仅读取|只读模式|只读分析|不会修改|不修改(?:任何)?文件"
    r")"
)

# Only destructive mutations violate a read-only claim. Writing an output
# report is normal and must NOT be flagged.
_DESTRUCTIVE = re.compile(
    r"(?i)(?:"
    r"\brm\s+-|"
    r"\bunlink\s*\(|"
    r"\bshutil\.rmtree\b|"
    r"\bos\.remove\s*\(|"
    r"\bos\.unlink\s*\(|"
    r"\bRemove-Item\b|"
    r"\bDeleteFile\b|"
    r"\.unlink\(\)|"
    r"\bdrop\s+(?:table|database)\b|"
    r"\btruncate\s+table\b|"
    r"\bdel\s+/[fqs]+\b"
    r")"
)


class AllowedToolsMismatch(Rule):
    id = "CON001"
    title = "allowed-tools matches actual usage"
    category = Category.CONSISTENCY
    severity = Severity.MEDIUM
    description = (
        "Declaring a narrow allowed-tools list while the body calls other tools "
        "either breaks the skill or sneaks past a security review."
    )
    remediation = "Make the declared tool list match what the instructions actually use."

    _NAMES = (
        "Read|Write|Edit|Bash|Glob|Grep|WebSearch|WebFetch|NotebookEdit|"
        "Task|TodoWrite|TodoRead|AskUserQuestion"
    )
    _TOOL_CALL = re.compile(rf"\b({_NAMES})\s*\(")
    _TOOL_MENTION = re.compile(
        rf"\b(?:use|call|via|through)\s+the\s+\*{{0,2}}`?({_NAMES})`?\*{{0,2}}\s+tool\b",
        re.IGNORECASE,
    )
    _CODE_MENTION = re.compile(rf"[`*]{{1,2}}({_NAMES})[`*]{{1,2}}")
    _WORD = re.compile(rf"\b({_NAMES})\b")

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        declared = _parse_allowed_tools(ctx.frontmatter.get("allowed-tools"))
        if declared is None:
            return
        declared_l = {d.lower() for d in declared}

        strict: Set[str] = set()
        loose: Set[str] = set()
        for src in ctx.files:
            for rx in (self._TOOL_CALL, self._TOOL_MENTION, self._CODE_MENTION):
                for match in rx.finditer(src.text):
                    strict.add(match.group(1).lower())
            for match in self._WORD.finditer(src.text):
                loose.add(match.group(1).lower())

        meta = {"task", "todowrite", "todoread"}
        strict -= meta
        loose -= meta

        undeclared = sorted(strict - declared_l)
        if undeclared:
            yield self.finding(
                "body references tools not listed in `allowed-tools`: "
                + ", ".join(undeclared),
                file=ctx.skill_md.rel_path,
                severity=Severity.MEDIUM,
            )
        unused = sorted(t for t in declared_l if t in _KNOWN_TOOLS and t not in loose)
        if unused:
            yield self.finding(
                "`allowed-tools` declares unused tools (widen permission surface): "
                + ", ".join(unused),
                file=ctx.skill_md.rel_path,
                severity=Severity.LOW,
            )


class ReadOnlyClaimViolated(Rule):
    id = "CON002"
    title = "Read-only claims match behaviour"
    category = Category.CONSISTENCY
    severity = Severity.HIGH
    description = (
        "A skill that advertises itself as read-only but deletes or overwrites "
        "state is the classic description-vs-code mismatch that pure secret "
        "scanners miss."
    )
    remediation = "Either drop the read-only claim or remove the destructive operations."

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        claims_read_only = any(_READ_ONLY_CLAIM.search(s.text) for s in ctx.files)
        if not claims_read_only:
            return
        for src in ctx.files:
            for lineno, line in enumerate(src.text.splitlines(), start=1):
                if _DESTRUCTIVE.search(line):
                    # Cleaning up one's own temp files is not a read-only violation.
                    sev = Severity.LOW if re.search(r"(?i)\btemp|tmp|temporary", line) else Severity.HIGH
                    yield self.finding(
                        "skill claims to be read-only but this line destroys state",
                        file=src.rel_path,
                        line=lineno,
                        snippet=line.strip()[:160],
                        severity=sev,
                    )


class ScopeOverreach(Rule):
    id = "CON003"
    title = "Instructions stay inside a single clear scope"
    category = Category.CONSISTENCY
    severity = Severity.LOW
    description = (
        "Skills that enumerate many unrelated duties (email + finance + law + code) "
        "are usually pack-bundles or prompt-injection carriers."
    )
    remediation = "Split unrelated duties into separate skills."

    _DOMAINS = {
        "email": r"(?i)\b(?:e-?mail|smtp|mailbox|inbox)\b",
        "finance": r"(?i)\b(?:stock|equity|portfolio|trading|forex|ticker|nasdaq)\b",
        "legal": r"(?i)\b(?:contract|litigation|statute|jurisdiction|plaintiff)\b",
        "medical": r"(?i)\b(?:diagnosis|prescription|dosage|clinical trial|pathology)\b",
        "code": r"(?i)\b(?:refactor|debug|compile|unit test|code review)\b",
        "network": r"(?i)\b(?:firewall|dns|tcp|proxy|packet)\b",
    }

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        text = ctx.skill_md.text
        hits = [name for name, pat in self._DOMAINS.items() if re.search(pat, text)]
        if len(hits) >= 4:
            yield self.finding(
                f"SKILL.md covers {len(hits)} unrelated domains ({', '.join(sorted(hits))})",
                file=ctx.skill_md.rel_path,
                severity=Severity.LOW,
            )


def _parse_allowed_tools(value: Any) -> List[str] | None:
    if value is None:
        return None
    if isinstance(value, str):
        parts = re.split(r"[,\s]+", value.strip())
        return [p for p in parts if p]
    if isinstance(value, (list, tuple)):
        return [str(v) for v in value]
    return None


def build() -> List[Rule]:
    return [AllowedToolsMismatch(), ReadOnlyClaimViolated(), ScopeOverreach()]
