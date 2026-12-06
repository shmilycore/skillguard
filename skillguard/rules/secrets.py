"""Credential / secret leakage rules."""

from __future__ import annotations

import re
from typing import Iterable, List, Pattern, Tuple

from ..models import Category, Finding, Severity
from ..rules.base import Rule, ScanContext, iter_matches, redact

# (rule suffix, severity, description, pattern)
_SECRET_PATTERNS: List[Tuple[str, Severity, str, Pattern]] = [
    (
        "AWS Access Key",
        Severity.CRITICAL,
        "hard-coded AWS access key id",
        re.compile(r"\b(?:AKIA|ASIA|ABIA|ACCA)[0-9A-Z]{16}\b"),
    ),
    (
        "AWS Secret Key",
        Severity.CRITICAL,
        "hard-coded AWS secret access key",
        re.compile(
            r"(?i)aws_secret_access_key\s*[:=]\s*['\"]?([A-Za-z0-9/+=]{30,})['\"]?"
        ),
    ),
    (
        "GitHub Token",
        Severity.CRITICAL,
        "hard-coded GitHub token",
        re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36,}\b"),
    ),
    (
        "GitHub PAT",
        Severity.CRITICAL,
        "hard-coded GitHub personal access token (fine-grained)",
        re.compile(r"\bgithub_pat_[A-Za-z0-9_]{22,}\b"),
    ),
    (
        "Slack Token",
        Severity.CRITICAL,
        "hard-coded Slack token",
        re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b"),
    ),
    (
        "OpenAI-style Key",
        Severity.CRITICAL,
        "hard-coded OpenAI-compatible API key",
        re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b"),
    ),
    (
        "Anthropic Key",
        Severity.CRITICAL,
        "hard-coded Anthropic API key",
        re.compile(r"\bsk-ant-[A-Za-z0-9_-]{20,}\b"),
    ),
    (
        "Stripe Key",
        Severity.CRITICAL,
        "hard-coded Stripe secret key",
        re.compile(r"\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{20,}\b"),
    ),
    (
        "Private Key Block",
        Severity.CRITICAL,
        "private key material embedded in the skill",
        re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----"),
    ),
    (
        "JWT",
        Severity.HIGH,
        "hard-coded JWT",
        re.compile(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b"),
    ),
    (
        "Database URL",
        Severity.CRITICAL,
        "database connection string with embedded credentials",
        re.compile(
            r"\b(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis|rediss|amqp)://"
            r"[^\s:'\"/]+:[^\s@'\"/]+@"
        ),
    ),
    (
        "Generic Password",
        Severity.HIGH,
        "hard-coded password / secret assignment",
        re.compile(
            r"(?i)\b(?:password|passwd|pwd|secret|token|api[_-]?key|access[_-]?key)"
            r"\s*[:=]\s*['\"][^'\"\s]{6,}['\"]"
        ),
    ),
    (
        "Bearer Token",
        Severity.HIGH,
        "hard-coded bearer token",
        re.compile(r"(?i)\bbearer\s+[A-Za-z0-9._\-]{20,}"),
    ),
    (
        "Basic Auth Header",
        Severity.HIGH,
        "hard-coded HTTP basic credentials",
        re.compile(r"(?i)\bauthorization\s*[:=]\s*['\"]?basic\s+[A-Za-z0-9+/=]{12,}"),
    ),
]

# Values that look secret-shaped but are clearly examples / placeholders.
_PLACEHOLDER = re.compile(
    r"(?i)(?:example|sample|dummy|placeholder|your[_-]?|xxx+|<[^>]+>|\{\{.*\}\}|\$\{.*\}|"
    r"changeme|redacted|fake|test[_-]?key|0{8,}|a{8,}|"
    r"must[-_]?not[-_]?leak|not[-_]?a[-_]?secret|your[_-]?key|insert[_-]?|"
    r"(?:secret|token|key|password|passwd)[-_]?\d{4,}|"
    r"\d{6,}$)"
)

# Paths where hardcoded values are almost always fixtures.
_TEST_PATH = re.compile(
    r"(?i)(?:^|/)(?:tests?|__tests__|fixtures?|mocks?|samples?|examples?|testdata)(?:/|$)|"
    r"(?:^|/)test_[^/]+$|(?:^|/)[^/]+\.(?:test|spec)\.[^/]+$|(?:^|/)[^/]+_test\.[^/]+$"
)


class CredentialLeak(Rule):
    id = "SEC001"
    title = "No hard-coded credentials"
    category = Category.SECURITY
    severity = Severity.CRITICAL
    description = (
        "A large-scale 2026 study of public agent-skill registries found credential "
        "leakage in roughly 3% of published skills. Secrets must never ship inside a skill."
    )
    remediation = (
        "Remove the secret, revoke it at the provider, and reference an environment "
        "variable (e.g. os.environ['MY_TOKEN']) instead."
    )

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        for src in ctx.files:
            in_test_path = bool(_TEST_PATH.search(src.rel_path.replace("\\", "/")))
            for label, severity, description, pattern in _SECRET_PATTERNS:
                for lineno, line, match in iter_matches(pattern, src.text):
                    secret = match.group(0)
                    if _PLACEHOLDER.search(secret):
                        continue
                    # Fixture/test files usually hold intentional dummy values.
                    # Keep unambiguous key material at full severity, but
                    # downgrade the generic assignment rule there.
                    effective = severity
                    if in_test_path and label == "Generic Password":
                        effective = Severity.LOW
                    yield self.finding(
                        f"{description} ({label}): value looks live; redacted={redact(secret)}",
                        file=src.rel_path,
                        line=lineno,
                        snippet=_scrub(line),
                        severity=effective,
                    )


class EnvFileCommitted(Rule):
    id = "SEC002"
    title = "No committed .env files"
    category = Category.SECURITY
    severity = Severity.HIGH
    description = "Committed .env files almost always carry real credentials."
    remediation = "Delete the .env file, rotate any leaked secrets, and add .env to .gitignore."

    _NAME = re.compile(r"(^|/)(\.env|.*\.env\.(local|prod|production|development|dev))$")

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        for src in ctx.files:
            if self._NAME.search(src.rel_path.replace("\\", "/")):
                yield self.finding(
                    "environment file is shipped inside the skill package",
                    file=src.rel_path,
                    severity=Severity.HIGH,
                )


def _scrub(line: str) -> str:
    """Reduce the chance of copying a secret out of a report line."""
    if len(line) > 160:
        line = line[:160] + "…"
    return line.strip()


def build() -> List[Rule]:
    return [CredentialLeak(), EnvFileCommitted()]
