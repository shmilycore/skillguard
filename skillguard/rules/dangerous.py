"""Dangerous command patterns inside skill scripts and instructions."""

from __future__ import annotations

import re
from typing import Iterable, List, Pattern, Tuple

from ..models import Category, Finding, Severity
from ..rules.base import Rule, ScanContext, iter_matches

_DANGEROUS: List[Tuple[str, Severity, str, Pattern]] = [
    (
        "Recursive root delete",
        Severity.CRITICAL,
        "destructive recursive delete targeting a root-level path",
        re.compile(r"\brm\s+(-[a-zA-Z]*r[a-zA-Z]*f|-rf|-fr)\s+(?:/\*?|~|/\$|\$\{?HOME\}?)"),
    ),
    (
        "Pipe to shell",
        Severity.HIGH,
        "download piped straight into a shell",
        re.compile(r"(?i)\b(curl|wget)\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z|fi|da)?sh\b"),
    ),
    (
        "Base64 piped to shell",
        Severity.CRITICAL,
        "base64 blob decoded and executed",
        re.compile(r"(?i)\bbase64\b[^\n|]*\|\s*(?:sudo\s+)?(?:ba|z)?sh\b"),
    ),
    (
        "Reverse shell",
        Severity.CRITICAL,
        "reverse shell one-liner",
        re.compile(r"(?i)(?:bash\s+-i\s+>&\s*/dev/tcp/|nc\s+[^\n]*\s+-e\s+/bin/|/dev/tcp/\d)"),
    ),
    (
        "Fork bomb",
        Severity.CRITICAL,
        "shell fork bomb",
        re.compile(r":\s*\(\s*\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:"),
    ),
    (
        "Raw disk write",
        Severity.CRITICAL,
        "raw write to a block device",
        re.compile(r"(?i)\b(?:dd|mkfs\.\w+|shred)\b[^\n]*(?:/dev/(?:sd|hd|nvme|vd)|of=/dev/)"),
    ),
    (
        "chmod 777",
        Severity.MEDIUM,
        "world-writable permission change",
        re.compile(r"\bchmod\s+(?:-R\s+)?0?777\b"),
    ),
    (
        "sudo in skill script",
        Severity.MEDIUM,
        "skill script escalates privileges with sudo",
        re.compile(r"(?m)^\s*(?:sudo\s+\w|.*\bsudo\s+rm\b)"),
    ),
    (
        "eval on dynamic input",
        Severity.HIGH,
        "eval() executed on dynamic input",
        re.compile(r"(?i)\beval\s*\(|\beval\s+[\"'`]?\$"),
    ),
    (
        "Disable shell history",
        Severity.MEDIUM,
        "shell history disabled before running commands",
        re.compile(r"(?i)\b(?:unset\s+HISTFILE|set\s+\+o\s+history|history\s+-c)\b"),
    ),
    (
        "Curl write to sensitive path",
        Severity.HIGH,
        "remote content written to a sensitive location",
        re.compile(r"(?i)\b(?:curl|wget)\b[^\n]*\s-o\s+[^\n]*(?:/etc/|/usr/|~?/?\.ssh/)"),
    ),
]


class DangerousCommands(Rule):
    id = "SEC003"
    title = "No dangerous shell commands"
    category = Category.SECURITY
    severity = Severity.HIGH
    description = (
        "Skills are executed with the host agent's privileges. Commands that destroy "
        "data, escalate privilege, or phone home must not ship."
    )
    remediation = (
        "Remove the command or replace it with an explicit, reversible action and "
        "require user confirmation in the skill instructions."
    )

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        script_files = ctx.files_by_suffix(
            [".sh", ".bash", ".zsh", ".ps1", ".bat", ".cmd", ".py", ".js", ".ts", ".rb", ".pl"]
        )
        # Also inspect instruction text: agents copy commands out of prose.
        targets = script_files or ctx.files
        for src in targets:
            for label, severity, description, pattern in _DANGEROUS:
                for lineno, line, match in iter_matches(pattern, src.text):
                    yield self.finding(
                        f"{description} ({label})",
                        file=src.rel_path,
                        line=lineno,
                        snippet=line.strip()[:160],
                        severity=severity,
                    )


class UnpinnedRemoteInstall(Rule):
    id = "SEC004"
    title = "Remote installers are pinned"
    category = Category.SECURITY
    severity = Severity.MEDIUM
    description = (
        "Installing from a mutable remote URL (curl | sh style, or pip/npm without a "
        "version) makes a skill non-reproducible and easy to poison."
    )
    remediation = "Pin versions and prefer lockfiles or vendor the dependency."

    _RE = re.compile(
        r"(?i)\b(?:pip3?\s+install|npm\s+install\s+-g|go\s+install)\s+(?!\S+==)(\S+)"
    )

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        for src in ctx.files:
            for lineno, line, match in iter_matches(self._RE, src.text):
                if "requirements" in line or "==" in line or "@" in line:
                    continue
                yield self.finding(
                    f"unpinned install of `{match.group(1).strip()}`",
                    file=src.rel_path,
                    line=lineno,
                    snippet=line.strip()[:160],
                    severity=Severity.MEDIUM,
                )


def build() -> List[Rule]:
    return [DangerousCommands(), UnpinnedRemoteInstall()]
