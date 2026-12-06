"""Tests for the frontmatter parser."""

import unittest

from skillguard.frontmatter import FrontmatterError, parse_frontmatter, split_frontmatter


class SplitTests(unittest.TestCase):
    def test_no_frontmatter(self):
        raw, body = split_frontmatter("# hello\n")
        self.assertIsNone(raw)
        self.assertEqual(body, "# hello\n")

    def test_with_frontmatter(self):
        text = "---\nname: x\n---\nbody\n"
        raw, body = split_frontmatter(text)
        self.assertEqual(raw, "name: x")
        self.assertEqual(body, "body\n")

    def test_bom_is_tolerated(self):
        text = "﻿---\nname: x\n---\nbody"
        raw, body = split_frontmatter(text)
        self.assertEqual(raw, "name: x")


class ParseTests(unittest.TestCase):
    def test_scalars(self):
        data, body = parse_frontmatter(
            "---\nname: demo\ncount: 3\nenabled: true\nempty:\n---\nB\n"
        )
        self.assertEqual(data["name"], "demo")
        self.assertEqual(data["count"], 3)
        self.assertIs(data["enabled"], True)
        self.assertIsNone(data["empty"])
        self.assertEqual(body, "B\n")

    def test_quoted_scalars(self):
        data, _ = parse_frontmatter('---\nname: "has: colon"\nother: \'raw\'\n---\n')
        self.assertEqual(data["name"], "has: colon")
        self.assertEqual(data["other"], "raw")

    def test_inline_list(self):
        data, _ = parse_frontmatter("---\nallowed-tools: [Read, Write, 'Glob']\n---\n")
        self.assertEqual(data["allowed-tools"], ["Read", "Write", "Glob"])

    def test_block_list(self):
        data, _ = parse_frontmatter("---\nallowed-tools:\n  - Read\n  - Write\n---\n")
        self.assertEqual(data["allowed-tools"], ["Read", "Write"])

    def test_folded_block(self):
        data, _ = parse_frontmatter("---\ndescription: >-\n  line one\n  line two\n---\n")
        self.assertEqual(data["description"], "line one line two")

    def test_literal_block(self):
        data, _ = parse_frontmatter("---\ndescription: |\n  line one\n  line two\n---\n")
        self.assertEqual(data["description"], "line one\nline two")

    def test_multiline_body_preserved(self):
        data, body = parse_frontmatter("---\nname: x\n---\n# Title\n\ntext\n")
        self.assertEqual(data["name"], "x")
        self.assertIn("# Title", body)

    def test_invalid_frontmatter_raises(self):
        # top-level sequence is not a mapping
        with self.assertRaises(FrontmatterError):
            parse_frontmatter("---\n[1, 2]\n---\nbody\n")

    def test_broken_yaml_raises(self):
        with self.assertRaises(FrontmatterError):
            parse_frontmatter("---\nfoo: [unclosed\n---\nbody\n")

    def test_minimal_parser_rejects_unterminated_flow(self):
        from skillguard.frontmatter import _parse_minimal

        with self.assertRaises(FrontmatterError):
            _parse_minimal("foo: [unclosed")
        with self.assertRaises(FrontmatterError):
            _parse_minimal("foo: {unclosed")

    def test_minimal_parser_invalid_line_raises(self):
        from skillguard.frontmatter import _parse_minimal

        with self.assertRaises(FrontmatterError):
            _parse_minimal(":::not yaml:::")

    def test_minimal_parser_parses_common_shapes(self):
        from skillguard.frontmatter import _parse_minimal

        data = _parse_minimal(
            "name: demo\n"
            "description: >-\n"
            "  line one\n"
            "  line two\n"
            "allowed-tools:\n"
            "  - Read\n"
            "  - Write\n"
            "tags: [a, b]\n"
        )
        self.assertEqual(data["name"], "demo")
        self.assertEqual(data["description"], "line one line two")
        self.assertEqual(data["allowed-tools"], ["Read", "Write"])
        self.assertEqual(data["tags"], ["a", "b"])

    def test_missing_frontmatter_returns_empty(self):
        data, body = parse_frontmatter("just text")
        self.assertEqual(data, {})
        self.assertEqual(body, "just text")


if __name__ == "__main__":
    unittest.main()
