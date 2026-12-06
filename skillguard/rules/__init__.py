"""Rule registry."""

from __future__ import annotations

from typing import Dict, List

from . import consistency, dangerous, injection, secrets, structure
from .base import Rule


def all_rules() -> List[Rule]:
    rules: List[Rule] = []
    rules.extend(structure.build())
    rules.extend(secrets.build())
    rules.extend(dangerous.build())
    rules.extend(injection.build())
    rules.extend(consistency.build())
    return rules


def rules_by_id() -> Dict[str, Rule]:
    return {r.id: r for r in all_rules()}


__all__ = ["Rule", "all_rules", "rules_by_id"]
