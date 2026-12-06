"""skillguard — security & quality auditor for Agent Skills (SKILL.md).

Scans skill packages for credential leakage, dangerous commands, prompt-injection
patterns, structural problems, and description/code mismatches.
"""

from __future__ import annotations

__version__ = "1.0.0"
__all__ = ["__version__"]

from .models import Category, Finding, ScanResult, Severity, SkillResult  # noqa: E402,F401
from .scanner import discover_skills, scan_path  # noqa: E402,F401
