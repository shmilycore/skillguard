"""Data models shared across skillguard."""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum
from typing import Any, Dict, List, Optional


class Severity(str, Enum):
    CRITICAL = "critical"
    HIGH = "high"
    MEDIUM = "medium"
    LOW = "low"
    INFO = "info"

    @property
    def rank(self) -> int:
        order = {
            Severity.INFO: 0,
            Severity.LOW: 1,
            Severity.MEDIUM: 2,
            Severity.HIGH: 3,
            Severity.CRITICAL: 4,
        }
        return order[self]

    @classmethod
    def from_string(cls, value: str) -> "Severity":
        try:
            return cls(value.strip().lower())
        except ValueError as exc:
            raise ValueError(
                f"unknown severity {value!r}; expected one of "
                + ", ".join(s.value for s in cls)
            ) from exc


class Category(str, Enum):
    STRUCTURE = "structure"
    SECURITY = "security"
    CONSISTENCY = "consistency"


@dataclass
class Finding:
    rule_id: str
    severity: Severity
    category: Category
    message: str
    file: str
    line: Optional[int] = None
    snippet: Optional[str] = None
    remediation: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "rule_id": self.rule_id,
            "severity": self.severity.value,
            "category": self.category.value,
            "message": self.message,
            "file": self.file,
            "line": self.line,
            "snippet": self.snippet,
            "remediation": self.remediation,
        }


@dataclass
class SkillResult:
    """Audit result for a single skill directory."""

    skill_path: str
    skill_name: str
    findings: List[Finding] = field(default_factory=list)
    files_scanned: List[str] = field(default_factory=list)
    score: int = 100
    grade: str = "A"
    error: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "skill_path": self.skill_path,
            "skill_name": self.skill_name,
            "score": self.score,
            "grade": self.grade,
            "error": self.error,
            "files_scanned": self.files_scanned,
            "findings": [f.to_dict() for f in self.findings],
            "summary": {
                "total": len(self.findings),
                "critical": self.count(Severity.CRITICAL),
                "high": self.count(Severity.HIGH),
                "medium": self.count(Severity.MEDIUM),
                "low": self.count(Severity.LOW),
                "info": self.count(Severity.INFO),
            },
        }

    def count(self, severity: Severity) -> int:
        return sum(1 for f in self.findings if f.severity is severity)

    @property
    def max_severity(self) -> Optional[Severity]:
        if not self.findings:
            return None
        return max((f.severity for f in self.findings), key=lambda s: s.rank)


@dataclass
class ScanResult:
    """Aggregate result for one or more skills."""

    target: str
    skills: List[SkillResult] = field(default_factory=list)
    tool_version: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return {
            "tool": "skillguard",
            "tool_version": self.tool_version,
            "target": self.target,
            "skill_count": len(self.skills),
            "skills": [s.to_dict() for s in self.skills],
            "totals": {
                "findings": sum(len(s.findings) for s in self.skills),
                "critical": sum(s.count(Severity.CRITICAL) for s in self.skills),
                "high": sum(s.count(Severity.HIGH) for s in self.skills),
                "medium": sum(s.count(Severity.MEDIUM) for s in self.skills),
                "low": sum(s.count(Severity.LOW) for s in self.skills),
                "info": sum(s.count(Severity.INFO) for s in self.skills),
                "worst_score": min((s.score for s in self.skills), default=100),
            },
        }
