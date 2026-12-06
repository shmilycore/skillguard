# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-06

### Added

- Initial public release of `skillguard`, a local security & quality auditor for Agent Skills (`SKILL.md` packages).
- **Structure rules** `SGR001`–`SGR006`: missing manifest, frontmatter validity, required fields, description quality, name/directory alignment, trivial body.
- **Security rules** `SEC001`–`SEC007`: credential leakage (AWS / GitHub / Slack / OpenAI-style / Stripe / JWT / private keys / DB URLs / generic assignments), committed `.env` files, dangerous shell commands, unpinned remote installs, prompt-injection patterns, hidden & bidi-control characters, Latin+Cyrillic/Greek homoglyph spoofing.
- **Consistency rules** `CON001`–`CON003`: `allowed-tools` vs actual usage, read-only claim vs destructive behaviour, multi-domain scope overreach.
- Deterministic 0–100 scoring with `A`–`F` grades and per-severity penalties.
- CLI: `skillguard scan` (text / JSON / Markdown reports, `--fail-on`, `--exclude`, `--output`), `skillguard rules`, `skillguard version`.
- CI-friendly exit codes (`0` clean, `1` findings, `2` usage error).
- Zero runtime dependencies; optional `skillguard[yaml]` extra for PyYAML.
- Built-in fallback frontmatter parser for environments without PyYAML.
- Secret redaction in all report formats.
- Placeholder-aware credential detection and test-path downgrades to reduce false positives.
- 65 unit tests covering the parser, every rule family, scoring, rendering and the CLI.

[1.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.0
