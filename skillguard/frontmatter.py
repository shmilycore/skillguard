"""Minimal YAML-frontmatter parser.

Uses PyYAML when available; otherwise falls back to a pragmatic parser that
covers the subset of YAML found in real-world SKILL.md files (scalars, inline
lists, block lists, literal/folded blocks).
"""

from __future__ import annotations

import re
from typing import Any, Dict, List, Optional, Tuple

try:  # pragma: no cover - exercised depending on environment
    import yaml  # type: ignore

    _HAS_YAML = True
except Exception:  # pragma: no cover
    yaml = None
    _HAS_YAML = False


_FM_RE = re.compile(r"\A---[ \t]*\r?\n(.*?)\r?\n---[ \t]*(?:\r?\n|\Z)", re.DOTALL)
_KEY_RE = re.compile(r"^(?P<key>[A-Za-z0-9_.-]+)[ \t]*:[ \t]*(?P<rest>.*)$")
_LIST_ITEM_RE = re.compile(r"^[ \t]*-[ \t]+(?P<item>.*)$")
_BOOL = {"true": True, "false": False, "yes": True, "no": False, "on": True, "off": False}
_NULL = {"null", "~", ""}


class FrontmatterError(ValueError):
    """Raised when frontmatter cannot be parsed."""


def has_frontmatter(text: str) -> bool:
    return bool(_FM_RE.match(text.lstrip("\ufeff")))


def split_frontmatter(text: str) -> Tuple[Optional[str], str]:
    """Return (raw_frontmatter_text, body). raw is None when absent."""
    if text.startswith("﻿"):
        text = text[1:]
    m = _FM_RE.match(text)
    if not m:
        return None, text
    return m.group(1), text[m.end():]


def parse_frontmatter(text: str) -> Tuple[Dict[str, Any], str]:
    """Parse a document with YAML frontmatter.

    Returns (data, body). data is {} when no frontmatter is present.
    Raises FrontmatterError when frontmatter is present but malformed.
    """
    raw, body = split_frontmatter(text)
    if raw is None:
        return {}, body
    if _HAS_YAML:
        try:
            loaded = yaml.safe_load(raw)  # type: ignore[union-attr]
        except Exception as exc:  # noqa: BLE001
            raise FrontmatterError(f"invalid YAML frontmatter: {exc}") from exc
        if loaded is None:
            return {}, body
        if not isinstance(loaded, dict):
            raise FrontmatterError("frontmatter must be a YAML mapping")
        return loaded, body
    return _parse_minimal(raw), body


# ---------------------------------------------------------------------------
# Fallback parser
# ---------------------------------------------------------------------------


def _parse_minimal(raw: str) -> Dict[str, Any]:
    data: Dict[str, Any] = {}
    lines = raw.splitlines()
    i = 0
    n = len(lines)
    while i < n:
        line = lines[i]
        if not line.strip() or line.lstrip().startswith("#"):
            i += 1
            continue
        m = _KEY_RE.match(line)
        if not m:
            raise FrontmatterError(f"cannot parse line {i + 1}: {line!r}")
        key = m.group("key")
        rest = m.group("rest").strip()
        i += 1

        if rest in {"|", ">", "|-", ">-", "|+", ">+"}:
            block, i = _consume_block(lines, i, folded=rest.startswith(">"))
            data[key] = block
        elif rest == "":
            # either a block list, a nested mapping (treated as raw text), or empty
            value, i = _consume_indented(lines, i)
            data[key] = value
        elif rest.startswith("[") and rest.endswith("]"):
            data[key] = _parse_inline_list(rest)
        elif rest.startswith("[") or rest.startswith("{"):
            raise FrontmatterError(
                f"unterminated flow collection in frontmatter line {i + 1}: {rest!r}"
            )
        else:
            data[key] = _parse_scalar(rest)
    return data


def _consume_block(lines: List[str], start: int, folded: bool) -> Tuple[str, int]:
    collected: List[str] = []
    i = start
    indent: Optional[int] = None
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            collected.append("")
            i += 1
            continue
        cur_indent = len(line) - len(line.lstrip(" "))
        if indent is None:
            if cur_indent == 0:
                break
            indent = cur_indent
        if cur_indent < indent:
            break
        collected.append(line[indent:])
        i += 1
    while collected and collected[-1] == "":
        collected.pop()
    if folded:
        # Folded style: single newlines become spaces; blank lines become newlines.
        parts: List[str] = []
        buf: List[str] = []
        for item in collected:
            if item == "":
                if buf:
                    parts.append(" ".join(buf))
                    buf = []
                parts.append("\n")
            else:
                buf.append(item)
        if buf:
            parts.append(" ".join(buf))
        text = "".join(parts)
    else:
        text = "\n".join(collected)
    return text.strip(), i


def _consume_indented(lines: List[str], start: int) -> Tuple[Any, int]:
    block: List[str] = []
    i = start
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        cur_indent = len(line) - len(line.lstrip(" "))
        if cur_indent == 0:
            break
        block.append(line)
        i += 1
    if not block:
        return None, i
    if all(_LIST_ITEM_RE.match(x) for x in block):
        items = []
        for x in block:
            item = _LIST_ITEM_RE.match(x).group("item").strip()  # type: ignore[union-attr]
            items.append(_parse_scalar(item))
        return items, i
    # Nested mapping / raw text — keep it as a string for diagnostics.
    return "\n".join(x.strip() for x in block if x.strip()), i


def _parse_inline_list(raw: str) -> List[Any]:
    inner = raw.strip()[1:-1]
    if not inner.strip():
        return []
    items: List[Any] = []
    buf = ""
    in_quote: Optional[str] = None
    for ch in inner:
        if in_quote:
            buf += ch
            if ch == in_quote:
                in_quote = None
            continue
        if ch in ("'", '"'):
            in_quote = ch
            buf += ch
            continue
        if ch == ",":
            items.append(_parse_scalar(buf.strip()))
            buf = ""
            continue
        buf += ch
    if buf.strip():
        items.append(_parse_scalar(buf.strip()))
    return items


def _parse_scalar(raw: str) -> Any:
    s = raw.strip()
    if len(s) >= 2 and s[0] == s[-1] and s[0] in ("'", '"'):
        return s[1:-1]
    low = s.lower()
    if low in _NULL:
        return None
    if low in _BOOL:
        return _BOOL[low]
    if re.fullmatch(r"[+-]?\d+", s):
        return int(s)
    if re.fullmatch(r"[+-]?\d*\.\d+", s):
        return float(s)
    return s
