#!/usr/bin/env python3
"""Run the full local CI suite — the same checks GitHub Actions performs.

Usage:
    python scripts/ci.py

Exit codes: 0 = all green, 1 = something failed.

This is the project's definition of "CI passes". Run it before every push
(see .githooks/pre-push, installed via `git config core.hooksPath .githooks`).
"""

from __future__ import annotations

import py_compile
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FAILED: list[str] = []


def step(label: str) -> None:
    print(f"\n=== {label} ===", flush=True)


def ok(label: str) -> None:
    print(f"OK   {label}")


def fail(label: str, detail: str = "") -> None:
    print(f"FAIL {label}" + (f" — {detail}" if detail else ""))
    FAILED.append(label)


def run(cmd: list[str], label: str, expect_exit: int = 0) -> None:
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    if proc.returncode == expect_exit:
        ok(label)
    else:
        tail = (proc.stderr or proc.stdout or "").strip().splitlines()[-3:]
        fail(label, f"exit {proc.returncode}, expected {expect_exit}; {' | '.join(tail)}")


def main() -> int:
    print("skillguard local CI", flush=True)

    step("1/5 syntax check (compileall)")
    bad = []
    for path in sorted(ROOT.rglob("*.py")):
        if any(part in {"__pycache__", ".venv", "skillguard.egg-info", ".git"} for part in path.parts):
            continue
        try:
            py_compile.compile(str(path), doraise=True)
        except py_compile.PyCompileError as exc:
            bad.append(f"{path}: {exc}")
    if bad:
        fail("compileall", "; ".join(bad)[:300])
    else:
        ok("all python sources compile")

    step("2/5 unit tests")
    run([sys.executable, "-m", "unittest", "discover", "-s", "tests", "-t", ".", "-q"], "unittest discover")

    step("3/5 CLI smoke — version & rules")
    run([sys.executable, "-m", "skillguard", "version"], "skillguard version")
    run([sys.executable, "-m", "skillguard", "rules"], "skillguard rules")

    step("4/5 CLI smoke — clean skill must pass (exit 0)")
    run(
        [sys.executable, "-m", "skillguard", "scan", "tests/fixtures/clean-skill", "--no-color", "--quiet", "--fail-on", "medium"],
        "clean-skill passes gate",
    )

    step("5/5 CLI smoke — leaky skill must fail the gate (exit 1)")
    run(
        [sys.executable, "-m", "skillguard", "scan", "tests/fixtures/leaky-skill", "--no-color", "--quiet", "--fail-on", "medium"],
        "leaky-skill trips the gate",
        expect_exit=1,
    )

    print()
    if FAILED:
        print(f"CFAILED — {len(FAILED)} step(s) failed: {', '.join(FAILED)}")
        return 1
    print("CI PASSED — safe to push")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
