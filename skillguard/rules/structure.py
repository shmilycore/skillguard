"""Structural / packaging rules for SKILL.md skills."""

from __future__ import annotations

import re
from typing import Iterable, List

from ..models import Category, Finding, Severity
from ..rules.base import Rule, ScanContext

MIN_DESC = 30
MAX_DESC = 1024


class MissingSkillMd(Rule):
    id = "SGR001"
    title = "SKILL.md is missing"
    category = Category.STRUCTURE
    severity = Severity.CRITICAL
    description = "A skill package must contain a SKILL.md manifest."
    remediation = "Create a SKILL.md with YAML frontmatter (name, description)."

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        # The scanner always reports through a SkillResult even when SKILL.md is
        # missing; we surface that as a finding so scores drop.
        if not ctx.skill_md.path.exists():
            yield self.finding(
                "SKILL.md not found in this skill directory",
                file=str(ctx.skill_dir / "SKILL.md"),
            )


class FrontmatterPresent(Rule):
    id = "SGR002"
    title = "YAML frontmatter is present and valid"
    category = Category.STRUCTURE
    severity = Severity.HIGH
    description = "SKILL.md must start with a YAML frontmatter block."
    remediation = (
        "Add a frontmatter block:\n"
        "---\nname: my-skill\ndescription: what this skill does and when to use it\n---"
    )

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        if not ctx.frontmatter:
            yield self.finding(
                "SKILL.md has no YAML frontmatter (or it failed to parse)",
                file=ctx.skill_md.rel_path,
                line=1,
            )
        for warning in ctx.parse_warnings:
            yield self.finding(warning, file=ctx.skill_md.rel_path, line=1)


class RequiredFields(Rule):
    id = "SGR003"
    title = "Required frontmatter fields exist"
    category = Category.STRUCTURE
    severity = Severity.HIGH
    description = "name and description are required by the Agent Skills spec."
    remediation = "Add the missing fields to the frontmatter block."

    REQUIRED = ("name", "description")

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        if not ctx.frontmatter:
            return
        for key in self.REQUIRED:
            value = ctx.frontmatter.get(key)
            if value is None or (isinstance(value, str) and not value.strip()):
                yield self.finding(
                    f"required frontmatter field `{key}` is missing or empty",
                    file=ctx.skill_md.rel_path,
                    line=1,
                )


class DescriptionQuality(Rule):
    id = "SGR004"
    title = "Description is informative"
    category = Category.STRUCTURE
    severity = Severity.MEDIUM
    description = (
        "The description drives skill discovery. It should say what the skill does "
        "and when to use it."
    )
    remediation = (
        "Write a description of at least "
        f"{MIN_DESC} characters that covers purpose and trigger conditions."
    )

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        desc = ctx.frontmatter.get("description")
        if not isinstance(desc, str):
            return
        text = desc.strip()
        if len(text) < MIN_DESC:
            yield self.finding(
                f"description is only {len(text)} characters; agents use it for "
                "skill discovery and need more context",
                file=ctx.skill_md.rel_path,
                line=1,
                severity=Severity.MEDIUM,
            )
        if len(text) > MAX_DESC:
            yield self.finding(
                f"description is {len(text)} characters; very long descriptions "
                "waste context budget",
                file=ctx.skill_md.rel_path,
                line=1,
                severity=Severity.LOW,
            )
        vague = ("todo", "tbd", "placeholder", "lorem ipsum", "待补充", "占位")
        low = text.lower()
        if any(v in low for v in vague):
            yield self.finding(
                "description looks like a placeholder",
                file=ctx.skill_md.rel_path,
                line=1,
                severity=Severity.LOW,
            )


class NameMatchesDirectory(Rule):
    id = "SGR005"
    title = "name matches the directory"
    category = Category.STRUCTURE
    severity = Severity.LOW
    description = "Keeping the frontmatter name aligned with the folder avoids install clashes."
    remediation = "Rename the folder or update `name:` so they match."

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        name = ctx.frontmatter.get("name")
        if not isinstance(name, str) or not name.strip():
            return
        folder = ctx.skill_dir.name
        normalized = re.sub(r"[^a-z0-9]+", "-", name.strip().lower()).strip("-")
        folder_norm = re.sub(r"[^a-z0-9]+", "-", folder.lower()).strip("-")
        if normalized and folder_norm and normalized != folder_norm:
            yield self.finding(
                f"frontmatter name `{name}` does not match directory `{folder}`",
                file=ctx.skill_md.rel_path,
                line=1,
                severity=Severity.LOW,
            )


class BodyNotTrivial(Rule):
    id = "SGR006"
    title = "SKILL.md body has real instructions"
    category = Category.STRUCTURE
    severity = Severity.MEDIUM
    description = "A skill with an empty body cannot guide an agent."
    remediation = "Document the workflow, constraints and output format."

    def check(self, ctx: ScanContext) -> Iterable[Finding]:
        body = ctx.body.strip()
        if len(body) < 40:
            yield self.finding(
                "SKILL.md body is nearly empty; agents cannot follow it",
                file=ctx.skill_md.rel_path,
                severity=Severity.MEDIUM,
            )


def build() -> List[Rule]:
    return [
        MissingSkillMd(),
        FrontmatterPresent(),
        RequiredFields(),
        DescriptionQuality(),
        NameMatchesDirectory(),
        BodyNotTrivial(),
    ]
