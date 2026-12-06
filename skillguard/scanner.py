"""Skill discovery and scanning orchestration."""

from __future__ import annotations

import os
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Set

from . import __version__
from .frontmatter import FrontmatterError, parse_frontmatter
from .models import ScanResult, Severity, SkillResult
from .rules import all_rules
from .rules.base import ScanContext, SourceFile

TEXT_SUFFIXES = {
    ".md", ".markdown", ".txt", ".rst",
    ".py", ".sh", ".bash", ".zsh", ".ps1", ".bat", ".cmd",
    ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx",
    ".rb", ".pl", ".php", ".go", ".rs", ".java", ".kt",
    ".yml", ".yaml", ".json", ".toml", ".ini", ".cfg", ".env",
    ".html", ".css", ".sql", ".graphql", ".csv",
}

SKIP_DIRS = {
    ".git", ".hg", ".svn", "node_modules", "__pycache__", ".venv", "venv",
    "dist", "build", ".tox", ".mypy_cache", ".pytest_cache", ".ruff_cache",
    ".idea", ".vscode",
}

MAX_FILE_BYTES = 512 * 1024
MAX_FILES_PER_SKILL = 300

SEVERITY_PENALTY: Dict[Severity, int] = {
    Severity.CRITICAL: 25,
    Severity.HIGH: 12,
    Severity.MEDIUM: 6,
    Severity.LOW: 2,
    Severity.INFO: 0,
}


def discover_skills(target: Path) -> List[Path]:
    """Return skill directories under *target* (or [target] itself).

    Nested skills (a SKILL.md inside another skill's tree) are returned too,
    so nothing is silently skipped.
    """
    target = target.resolve()
    if target.is_file():
        return [target.parent] if target.name.lower() == "skill.md" else []
    if not target.exists():
        return []
    return _walk_for_skills(target)


def _walk_for_skills(root: Path) -> List[Path]:
    found: List[Path] = []
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS and not d.startswith(".")]
        if any(f.lower() == "skill.md" for f in files):
            found.append(Path(dirpath))
    return sorted(found)


def scan_path(
    target: os.PathLike | str,
    exclude: Sequence[str] = (),
    rules=None,
) -> ScanResult:
    root = Path(target)
    if not root.exists():
        raise FileNotFoundError(f"path does not exist: {root}")

    skill_dirs = discover_skills(root)
    result = ScanResult(target=str(root), tool_version=__version__)
    active_rules = list(rules) if rules is not None else all_rules()
    exclude_set: Set[str] = set(exclude or ())

    for skill_dir in skill_dirs:
        result.skills.append(_scan_skill(skill_dir, active_rules, exclude_set))
    return result


def _scan_skill(skill_dir: Path, rules, exclude_set: Set[str]) -> SkillResult:
    skill_md = skill_dir / "SKILL.md"
    if not skill_md.is_file():
        alt = skill_dir / "skill.md"
        if alt.is_file():
            skill_md = alt

    files = _collect_files(skill_dir, exclude_set)
    rel_map = {f.path: f for f in files}

    warnings: List[str] = []
    frontmatter: Dict = {}
    body = ""
    name = skill_dir.name

    if skill_md.is_file():
        src = rel_map.get(skill_md.resolve()) or SourceFile(
            path=skill_md, rel_path="SKILL.md", text=_read_text(skill_md)
        )
        try:
            frontmatter, body = parse_frontmatter(src.text)
        except FrontmatterError as exc:
            warnings.append(f"frontmatter parse error: {exc}")
            body = src.text
        raw_name = frontmatter.get("name")
        if isinstance(raw_name, str) and raw_name.strip():
            name = raw_name.strip()
        skill_md_src = src
    else:
        skill_md_src = SourceFile(path=skill_md, rel_path="SKILL.md", text="")

    ctx = ScanContext(
        skill_dir=skill_dir,
        skill_name=name,
        frontmatter=frontmatter,
        body=body,
        skill_md=skill_md_src,
        files=files,
        parse_warnings=warnings,
    )

    findings = []
    for rule in rules:
        try:
            findings.extend(list(rule.check(ctx)))
        except Exception as exc:  # noqa: BLE001 - a broken rule must not abort the scan
            from .models import Category, Finding

            findings.append(
                Finding(
                    rule_id="SGR000",
                    severity=Severity.INFO,
                    category=Category.STRUCTURE,
                    message=f"rule {rule.id} crashed: {exc}",
                    file="skillguard",
                )
            )

    findings.sort(key=lambda f: (-f.severity.rank, f.rule_id, f.file, f.line or 0))

    result = SkillResult(
        skill_path=str(skill_dir),
        skill_name=name,
        findings=findings,
        files_scanned=[f.rel_path for f in files],
    )
    if not skill_md.is_file():
        result.error = "SKILL.md missing"
        result.score = 0
        result.grade = "F"
    else:
        result.score = compute_score(findings)
        result.grade = grade_for(result.score)
    return result


def compute_score(findings) -> int:
    score = 100
    for f in findings:
        score -= SEVERITY_PENALTY.get(f.severity, 0)
    return max(0, min(100, score))


def grade_for(score: int) -> str:
    if score >= 90:
        return "A"
    if score >= 80:
        return "B"
    if score >= 70:
        return "C"
    if score >= 60:
        return "D"
    return "F"


def _collect_files(skill_dir: Path, exclude_set: Set[str]) -> List[SourceFile]:
    collected: List[SourceFile] = []
    for root, dirs, files in os.walk(skill_dir):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS and not d.startswith(".")]
        # Nested skills are audited on their own; do not double-count them here.
        dirs[:] = [
            d for d in dirs
            if not ((Path(root) / d / "SKILL.md").is_file() or (Path(root) / d / "skill.md").is_file())
        ]
        for fname in sorted(files):
            path = Path(root) / fname
            rel = path.relative_to(skill_dir).as_posix()
            if _excluded(rel, exclude_set):
                continue
            suffix = path.suffix.lower()
            # extensionless files like `LICENSE`, `Makefile`, `.env` are still useful
            if suffix and suffix not in TEXT_SUFFIXES and fname.lower() not in {
                "makefile", "dockerfile", "procfile", "license", "copying",
            }:
                continue
            try:
                if path.stat().st_size > MAX_FILE_BYTES:
                    continue
            except OSError:
                continue
            text = _read_text(path)
            if text is None:
                continue
            collected.append(SourceFile(path=path.resolve(), rel_path=rel, text=text))
            if len(collected) >= MAX_FILES_PER_SKILL:
                return collected
    return collected


def _excluded(rel: str, exclude_set: Set[str]) -> bool:
    rel_norm = rel.replace("\\", "/")
    for pattern in exclude_set:
        pattern = pattern.strip().replace("\\", "/")
        if not pattern:
            continue
        if pattern in rel_norm or Path(rel_norm).match(pattern):
            return True
    return False


def _read_text(path: Path) -> Optional[str]:
    try:
        data = path.read_bytes()
    except OSError:
        return None
    if b"\x00" in data[:8192]:
        return None
    for encoding in ("utf-8", "utf-8-sig", "gb18030", "latin-1"):
        try:
            return data.decode(encoding)
        except UnicodeDecodeError:
            continue
    return None
