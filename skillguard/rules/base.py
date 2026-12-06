"""Rule base types and shared scanning context."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Sequence

from ..models import Category, Finding, Severity


@dataclass
class SourceFile:
    path: Path
    rel_path: str
    text: str

    def lines(self) -> List[str]:
        return self.text.splitlines()


@dataclass
class ScanContext:
    """Everything a rule needs to inspect one skill."""

    skill_dir: Path
    skill_name: str
    frontmatter: Dict[str, Any]
    body: str
    skill_md: SourceFile
    files: List[SourceFile]
    parse_warnings: List[str] = field(default_factory=list)

    @property
    def all_text(self) -> str:
        return "\n".join(f.text for f in self.files)

    def files_by_suffix(self, suffixes: Sequence[str]) -> List[SourceFile]:
        wanted = {s.lower() for s in suffixes}
        return [f for f in self.files if f.path.suffix.lower() in wanted]


class Rule:
    """Base class for all skillguard rules."""

    id: str = "SGR000"
    title: str = "Unnamed rule"
    category: Category = Category.STRUCTURE
    severity: Severity = Severity.MEDIUM
    description: str = ""
    remediation: str = ""

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        raise NotImplementedError

    def finding(
        self,
        message: str,
        file: str,
        line: Optional[int] = None,
        snippet: Optional[str] = None,
        severity: Optional[Severity] = None,
        remediation: Optional[str] = None,
    ) -> Finding:
        return Finding(
            rule_id=self.id,
            severity=severity or self.severity,
            category=self.category,
            message=message,
            file=file,
            line=line,
            snippet=snippet,
            remediation=remediation or self.remediation or None,
        )


def iter_matches(pattern: re.Pattern, text: str) -> Iterable[tuple]:
    """Yield (line_number, line_text, match) for every regex hit in text."""
    for idx, line in enumerate(text.splitlines(), start=1):
        for m in pattern.finditer(line):
            yield idx, line, m


def redact(value: str, keep: int = 4) -> str:
    """Redact a secret-looking string for safe display in reports.

    Prefers the actual secret payload (the last quoted string, or the text
    after ``=``/``:``) so key names are not masked by mistake.
    """
    payload = value
    m = re.search(r"[\"']([^\"']+)[\"']", value)
    if m:
        payload = m.group(1)
    else:
        m = re.search(r"[:=]\s*(\S+)", value)
        if m:
            payload = m.group(1).strip().strip("'\"")
    if len(payload) <= keep * 2:
        return payload[:1] + "*" * max(len(payload) - 1, 1)
    return payload[:keep] + "*" * (len(payload) - keep * 2) + payload[-keep:]
