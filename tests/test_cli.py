"""CLI behaviour tests."""

import json
import unittest
from pathlib import Path

from skillguard.cli import main

FIXTURES = Path(__file__).resolve().parent / "fixtures"


class CliTests(unittest.TestCase):
    def test_version(self):
        self.assertEqual(main(["version"]), 0)

    def test_rules_text(self):
        self.assertEqual(main(["rules"]), 0)

    def test_rules_json(self):
        import contextlib
        import io

        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = main(["rules", "--format", "json"])
        self.assertEqual(code, 0)
        payload = json.loads(buf.getvalue())
        self.assertGreater(len(payload), 5)
        self.assertIn("id", payload[0])

    def test_scan_clean_exits_zero(self):
        code = main([
            "scan", str(FIXTURES / "clean-skill"),
            "--no-color", "--quiet", "--fail-on", "medium",
        ])
        self.assertEqual(code, 0)

    def test_scan_leaky_exits_nonzero(self):
        code = main([
            "scan", str(FIXTURES / "leaky-skill"),
            "--no-color", "--quiet", "--fail-on", "medium",
        ])
        self.assertEqual(code, 1)

    def test_scan_fail_on_none(self):
        code = main([
            "scan", str(FIXTURES / "leaky-skill"),
            "--no-color", "--quiet", "--fail-on", "none",
        ])
        self.assertEqual(code, 0)

    def test_scan_writes_output_file(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "report.json"
            code = main([
                "scan", str(FIXTURES / "leaky-skill"),
                "--format", "json", "--output", str(out), "--quiet", "--no-color",
            ])
            self.assertEqual(code, 1)
            payload = json.loads(out.read_text(encoding="utf-8"))
            self.assertEqual(payload["tool"], "skillguard")

    def test_missing_path_is_usage_error(self):
        self.assertEqual(main(["scan", str(FIXTURES / "nope")]), 2)

    def test_no_command_prints_help(self):
        self.assertEqual(main([]), 2)


if __name__ == "__main__":
    unittest.main()
