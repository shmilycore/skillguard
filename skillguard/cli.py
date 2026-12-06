"""Command-line interface for skillguard."""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path
from typing import List, Optional, Sequence

from . import __version__
from .models import Severity
from .report import render
from .rules import all_rules
from .scanner import scan_path

EXIT_OK = 0
EXIT_FINDINGS = 1
EXIT_USAGE = 2


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="skillguard",
        description=(
            "Security & quality auditor for Agent Skills (SKILL.md packages). "
            "Finds credential leakage, dangerous commands, prompt-injection "
            "patterns and description/code mismatches."
        ),
    )
    parser.add_argument(
        "--version", action="version", version=f"skillguard {__version__}"
    )
    sub = parser.add_subparsers(dest="command")

    scan_p = sub.add_parser("scan", help="scan one skill, or a tree of skills")
    scan_p.add_argument("path", help="skill directory (or a folder containing skills)")
    scan_p.add_argument(
        "--format",
        choices=["text", "json", "markdown"],
        default="text",
        help="output format (default: text)",
    )
    scan_p.add_argument("--output", "-o", help="write the report to a file")
    scan_p.add_argument(
        "--fail-on",
        choices=["none", "low", "medium", "high", "critical"],
        default="medium",
        help="exit 1 when findings at or above this severity exist (default: medium)",
    )
    scan_p.add_argument(
        "--exclude",
        action="append",
        default=[],
        metavar="GLOB",
        help="skip paths containing this substring/glob (repeatable)",
    )
    scan_p.add_argument(
        "--quiet", "-q", action="store_true", help="suppress the report body"
    )
    scan_p.add_argument(
        "--no-color", action="store_true", help="disable ANSI colours"
    )

    rules_p = sub.add_parser("rules", help="list all built-in rules")
    rules_p.add_argument(
        "--format", choices=["text", "json"], default="text", help="output format"
    )

    sub.add_parser("version", help="print the version and exit")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = build_parser()
    args = parser.parse_args(list(argv) if argv is not None else None)

    if not args.command:
        parser.print_help()
        return EXIT_USAGE

    if args.command == "version":
        print(f"skillguard {__version__}")
        return EXIT_OK

    if args.command == "rules":
        return _cmd_rules(args)

    if args.command == "scan":
        return _cmd_scan(args)

    parser.error(f"unknown command {args.command!r}")
    return EXIT_USAGE


def _cmd_rules(args) -> int:
    rules = all_rules()
    if args.format == "json":
        import json

        payload = [
            {
                "id": r.id,
                "title": r.title,
                "category": r.category.value,
                "severity": r.severity.value,
                "description": r.description,
                "remediation": r.remediation,
            }
            for r in rules
        ]
        print(json.dumps(payload, indent=2, ensure_ascii=False))
        return EXIT_OK
    width = max(len(r.id) for r in rules) + 2
    for r in rules:
        print(f"{r.id.ljust(width)}{r.severity.value.upper():<9}{r.category.value:<13}{r.title}")
    print(f"\n{len(rules)} rules")
    return EXIT_OK


def _cmd_scan(args) -> int:
    path = Path(args.path)
    try:
        result = scan_path(path, exclude=args.exclude or ())
    except FileNotFoundError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return EXIT_USAGE
    except NotADirectoryError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return EXIT_USAGE

    report = render(
        result,
        fmt=args.format,
        color=False if (args.no_color or args.output) else None,
    )

    if args.output:
        out = Path(args.output)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(report, encoding="utf-8")
        if not args.quiet:
            print(f"report written to {out}")
    elif not args.quiet:
        print(report)

    return _exit_code(result, args.fail_on)


def _exit_code(result, fail_on: str) -> int:
    if fail_on == "none":
        return EXIT_OK
    threshold = Severity.from_string(fail_on)
    for skill in result.skills:
        for finding in skill.findings:
            if finding.severity.rank >= threshold.rank:
                return EXIT_FINDINGS
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
