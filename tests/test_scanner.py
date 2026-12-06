"""Scanner, scoring and report tests."""

import json
import unittest
from pathlib import Path

from skillguard.models import Finding, Severity
from skillguard.report import render
from skillguard.scanner import compute_score, discover_skills, grade_for, scan_path

FIXTURES = Path(__file__).resolve().parent / "fixtures"


class ScoringTests(unittest.TestCase):
    def test_compute_score_clamps(self):
        f = Finding(
            rule_id="X", severity=Severity.CRITICAL, category="security",  # type: ignore[arg-type]
            message="m", file="a",
        )
        self.assertEqual(compute_score([f] * 10), 0)

    def test_grades(self):
        self.assertEqual(grade_for(100), "A")
        self.assertEqual(grade_for(90), "A")
        self.assertEqual(grade_for(89), "B")
        self.assertEqual(grade_for(60), "D")
        self.assertEqual(grade_for(59), "F")


class DiscoveryTests(unittest.TestCase):
    def test_discovers_fixture_tree(self):
        found = discover_skills(FIXTURES)
        names = {p.name for p in found}
        self.assertLessEqual({"clean-skill", "leaky-skill", "injection-skill", "messy-skill"}, names)

    def test_single_skill_dir(self):
        found = discover_skills(FIXTURES / "clean-skill")
        self.assertEqual(len(found), 1)

    def test_missing_path_raises(self):
        with self.assertRaises(FileNotFoundError):
            scan_path(FIXTURES / "does-not-exist")

    def test_nested_skills_are_all_discovered(self):
        import shutil
        import tempfile

        base = Path(tempfile.mkdtemp(prefix="sg-nest-"))
        try:
            outer = base / "outer"
            inner = outer / "inner"
            inner.mkdir(parents=True)
            template = (
                "---\nname: {name}\ndescription: >-\n"
                "  This description is long enough to pass the quality gate checks\n"
                "  and matches the directory name for a clean score.\n---\n"
                "# {name}\n\nUse the **Read** tool to inspect the files.\n"
            )
            (outer / "SKILL.md").write_text(template.format(name="outer"), encoding="utf-8")
            (inner / "SKILL.md").write_text(template.format(name="inner"), encoding="utf-8")

            found = discover_skills(base)
            self.assertEqual({p.name for p in found}, {"outer", "inner"})

            # Parent must not absorb the nested skill's files.
            result = scan_path(base)
            self.assertEqual(len(result.skills), 2)
            dirs = {Path(s.skill_path).name for s in result.skills}
            self.assertEqual(dirs, {"outer", "inner"})
            for s in result.skills:
                if Path(s.skill_path).name == "outer":
                    self.assertNotIn("inner/SKILL.md", s.files_scanned)
                self.assertEqual(s.score, 100, [f.message for f in s.findings])
        finally:
            shutil.rmtree(base, ignore_errors=True)

    def test_missing_path_returns_empty_discovery(self):
        self.assertEqual(discover_skills(FIXTURES / "does-not-exist"), [])


class ReportTests(unittest.TestCase):
    def setUp(self):
        self.result = scan_path(FIXTURES / "clean-skill")

    def test_json_is_valid(self):
        payload = json.loads(render(self.result, "json"))
        self.assertEqual(payload["tool"], "skillguard")
        self.assertEqual(payload["skill_count"], 1)
        self.assertIn("totals", payload)

    def test_text_contains_header(self):
        text = render(self.result, "text", color=False)
        self.assertIn("skillguard", text)
        self.assertIn("clean-skill", text)

    def test_markdown_has_table_or_clean_note(self):
        md = render(self.result, "markdown")
        self.assertIn("# skillguard report", md)
        self.assertIn("No findings", md)

    def test_json_with_findings(self):
        result = scan_path(FIXTURES / "leaky-skill")
        payload = json.loads(render(result, "json"))
        self.assertGreater(payload["totals"]["findings"], 0)
        self.assertGreater(payload["totals"]["critical"], 0)


if __name__ == "__main__":
    unittest.main()
