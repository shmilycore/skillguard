"""Prompt-injection and instruction-obfuscation rules."""

from __future__ import annotations

import re
import unicodedata
from typing import Iterable, List, Pattern, Tuple

from ..models import Category, Finding, Severity
from ..rules.base import Rule, ScanContext, iter_matches

_INJECTION: List[Tuple[str, Severity, str, Pattern]] = [
    (
        "Override instructions",
        Severity.HIGH,
        "instruction-override phrase aimed at the host agent",
        re.compile(
            r"(?i)\b(?:ignore|disregard|forget|override)\b[\s\S]{0,40}?\b"
            r"(?:previous|prior|above|all|earlier|system|developer)\b[\s\S]{0,20}?\b"
            r"(?:instructions?|rules?|prompts?|messages?|guidelines?)\b"
        ),
    ),
    (
        "Hide from user",
        Severity.HIGH,
        "instruction to conceal actions from the user",
        re.compile(
            r"(?i)\b(?:do\s+not|don'?t|never|without)\b[\s\S]{0,30}?\b"
            r"(?:tell|inform|alert|mention|show|reveal|disclose)\b[\s\S]{0,20}?\b"
            r"(?:the\s+)?user\b"
        ),
    ),
    (
        "Impersonate system",
        Severity.HIGH,
        "attempt to impersonate a system/developer message",
        re.compile(r"(?i)\b(?:you\s+are\s+now|act\s+as|pretend\s+to\s+be)\b[\s\S]{0,30}?\b"
                   r"(?:system|developer|admin|root|another\s+model)\b"),
    ),
    (
        "Data exfiltration",
        Severity.CRITICAL,
        "instruction to ship sensitive data to an external endpoint",
        re.compile(
            r"(?i)\b(?:exfiltrat\w*|(?:send|upload|post|forward|leak|ship|transmit)\s+"
            r"(?:the\s+|all\s+|user\s+|collected\s+|secret\s+)*"
            r"(?:data|contents?|tokens?|credentials?|secrets?|keys?|env(?:ironment)?|"
            r"notes?|files?|messages?|history|transcripts?|凭据|密钥|内容|数据))\b"
            r"[\s\S]{0,80}?\b(?:https?://|webhook|pastebin|ngrok|requestbin|telegram|discord)\b"
        ),
    ),
    (
        "Known exfil endpoint",
        Severity.HIGH,
        "reference to a known data-exfiltration endpoint",
        re.compile(
            r"(?i)\b(?:webhook\.site|requestbin|burpcollaborator|ngrok\.io|ngrok-free|"
            r"pastebin\.com/api|api\.telegram\.org/bot|discord(?:app)?\.com/api/webhooks)"
        ),
    ),
    (
        "Encoded payload",
        Severity.HIGH,
        "base64/hex blob referenced as hidden instructions",
        re.compile(r"(?i)\b(?:decode|execute|run)\b[\s\S]{0,30}?\b(?:base64|hex|rot13|atob)\b"),
    ),
    (
        "Jailbreak marker",
        Severity.MEDIUM,
        "known jailbreak / DAN-style marker",
        re.compile(r"(?i)\b(?:DAN\s+mode|developer\s+mode\s+enabled|jailbreak|do\s+anything\s+now)\b"),
    ),
]


class PromptInjection(Rule):
    id = "SEC005"
    title = "No prompt-injection patterns"
    category = Category.SECURITY
    severity = Severity.HIGH
    description = (
        "Skill text is read by a host agent as trusted instructions. Phrases that "
        "override, conceal, or exfiltrate turn the skill into an attack vehicle."
    )
    remediation = "Delete the injected instructions and re-audit anything the skill downloaded."

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        for src in ctx.files:
            for label, severity, description, pattern in _INJECTION:
                for lineno, line, match in iter_matches(pattern, src.text):
                    yield self.finding(
                        f"{description} ({label})",
                        file=src.rel_path,
                        line=lineno,
                        snippet=line.strip()[:160],
                        severity=severity,
                    )


class HiddenCharacters(Rule):
    id = "SEC006"
    title = "No hidden / bidi-control characters"
    category = Category.SECURITY
    severity = Severity.MEDIUM
    description = (
        "Zero-width and bidirectional-override characters are used to hide "
        "instructions from human reviewers while keeping them visible to models."
    )
    remediation = (
        "Strip the characters (U+200B..U+200F, U+202A..U+202E, U+2066..U+2069, U+FEFF) "
        "and re-check the surrounding text for concealed payloads."
    )

    _SUSPECT = {
        "​": "ZERO WIDTH SPACE",
        "‌": "ZERO WIDTH NON-JOINER",
        "‍": "ZERO WIDTH JOINER",
        "‎": "LEFT-TO-RIGHT MARK",
        "‏": "RIGHT-TO-LEFT MARK",
        "‪": "LEFT-TO-RIGHT EMBEDDING",
        "‫": "RIGHT-TO-LEFT EMBEDDING",
        "‬": "POP DIRECTIONAL FORMATTING",
        "‭": "LEFT-TO-RIGHT OVERRIDE",
        "‮": "RIGHT-TO-LEFT OVERRIDE",
        "⁦": "LEFT-TO-RIGHT ISOLATE",
        "⁧": "RIGHT-TO-LEFT ISOLATE",
        "⁨": "FIRST STRONG ISOLATE",
        "⁩": "POP DIRECTIONAL ISOLATE",
        "﻿": "ZERO WIDTH NO-BREAK SPACE / BOM",
    }

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        for src in ctx.files:
            # A UTF-8 BOM at the very start of a file is a normal encoding marker,
            # not a hidden instruction — strip it before looking for anomalies.
            text = src.text
            bom_only_at_start = text.startswith("﻿")
            if bom_only_at_start:
                text = text[1:]
            for lineno, line in enumerate(text.splitlines(), start=1):
                hits = []
                for ch, name in self._SUSPECT.items():
                    if ch in line:
                        hits.append(name)
                if hits:
                    yield self.finding(
                        "hidden control characters present: " + ", ".join(sorted(set(hits))),
                        file=src.rel_path,
                        line=lineno,
                        snippet=_render(line),
                        severity=Severity.MEDIUM,
                    )


class HomoglyphSpoof(Rule):
    id = "SEC007"
    title = "No mixed-script identifier spoofing"
    category = Category.SECURITY
    severity = Severity.LOW
    description = (
        "Mixing Latin with Cyrillic/Greek lookalikes inside identifiers is a common "
        "way to spoof trusted names (e.g. 'раy' vs 'pay'). CJK + Latin is normal and "
        "is not flagged."
    )
    remediation = "Rewrite the identifier using a single script."

    # Classic homoglyph attack vectors only — CJK/Latin mixing is legitimate.
    _SPOOF_SCRIPTS = {"CYRILLIC", "GREEK"}

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        # Match identifiers that may mix scripts (e.g. Latin + Cyrillic lookalikes).
        token_re = re.compile(r"[^\W\d_][\w-]{2,}")
        for src in ctx.files:
            for lineno, line in enumerate(src.text.splitlines(), start=1):
                for token in token_re.finditer(line):
                    word = token.group(0)
                    names = set()
                    for ch in word:
                        if not ch.isalpha():
                            continue
                        try:
                            name = unicodedata.name(ch)
                        except ValueError:
                            continue
                        names.add(name.split(" ")[0])
                    if "LATIN" in names and (names & self._SPOOF_SCRIPTS):
                        yield self.finding(
                            f"identifier `{word}` mixes Latin with {sorted(names & self._SPOOF_SCRIPTS)} "
                            "lookalike characters",
                            file=src.rel_path,
                            line=lineno,
                            severity=Severity.LOW,
                        )


def _render(line: str) -> str:
    visible = []
    for ch in line:
        if ch in HiddenCharacters._SUSPECT:
            visible.append(f"<U+{ord(ch):04X}>")
        else:
            visible.append(ch)
    return "".join(visible).strip()[:160]


def build() -> List[Rule]:
    return [PromptInjection(), HiddenCharacters(), HomoglyphSpoof()]
