# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.1.2] - 2026-12-13

### Fixed

- **The scanner no longer audits itself.** The running skillguard executable
  (and byte-identical renamed copies) is skipped during discovery — its
  binary embeds every rule pattern and previously produced absurd
  self-reports ("jailbreak marker" flagging the jailbreak detector).
- Binary string scanning drops regex/pattern-source runs (`(?i)`, `\s`, `[^`…)
  and very long printable blobs (documentation that merely *mentions*
  dangerous commands), killing false positives in security tools and rule
  engines while keeping real command strings under 512 chars.
- Interactive-mode prompt no longer suggests "scan the folder skillguard is
  in" (which invited scanning a downloads directory); empty-scan messages
  now mention both skill forms.
- Interactive mode accepts dragged-in skill **files** (`.exe`/scripts) as
  well as folders — the scanner already supported single-file targets.
- Windows icon no longer shows a white halo / broken white arcs on dark
  taskbars: the generated artwork's edge highlight stroke is erased via
  flood-fill and transparent edges are defringed to the icon's navy.

### Added

- **Standalone skill types.** Executables (`.exe` `.dll` `.com` `.scr` `.jar`,
  native ELF / Mach-O, extensionless Linux runners) and scripts (`.ps1`
  `.bat` `.cmd` `.sh` `.py` `.js` `.rb` `.lua` …) outside SKILL.md packages are
  now discovered and audited as skills — security rules only (structure rules
  stay package-specific). Binaries are scanned through built-in string
  extraction (ASCII + UTF-16LE, 10 MB cap); text scripts keep real line
  numbers. Binaries inside a package are strings-scanned too. JSON reports
  gain a `kind` field (`package` / `standalone`).
- **Double-click UX.** Launching `skillguard.exe` with no arguments now opens
  an interactive scan: drop in a folder (or press Enter for the current one),
  get the HTML report opened in your browser — no terminal knowledge needed,
  and the window no longer flashes and closes. New `skillguard report <path>`
  command does the same programmatically (`--no-open`, `--compare`).
- **Application icon & version metadata** embedded in the Windows exe
  (Explorer / taskbar now show a real icon; FileDescription / ProductName /
  version info included). `build.rs` locates `rc.exe` from the Windows SDK
  without registry access.
- **Standalone release binaries.** GitHub Releases now ship download-and-run
  executables (Windows x64 / Linux x64+ARM64 / macOS Intel+Apple Silicon),
  CRT-static on Windows and musl-static on Linux, with `.sha256` checksums.
  A `Release binaries` workflow builds and attaches them automatically on
  every release. The README install path is now "download and run — nothing
  to install"; building from source is a contributors-only footnote.
- `--format html`: a self-contained editorial-style HTML report for
  non-developers — score card (grade ring + per-skill chips + severity bars),
  findings list with remediation hints, and a **trend comparison** section
  (`--compare <previous-report.json>` diffs score and finding counts against an
  earlier `--format json` report). Offline-friendly: inline CSS, fonts with
  local fallbacks, no JavaScript.

## [2.1.1] - 2026-12-10

### Fixed

- `fail_on = "none"` in `.skillguard.toml` was rejected with a
  self-contradictory error, even though `--fail-on none` has always worked.
  The config now accepts it and disables the gate.
- `--fail-on info` (and `fail_on = "info"` in the config) is now accepted
  consistently; the CLI gate previously rejected `info` while the config
  parser allowed it.
- Custom rule ids are now strictly validated (letters, digits, `_`, `-`) and
  escaped in `rules --format json`, closing a malformed-JSON injection.
- Directory discovery no longer descends through symlinked directories
  (matching `os.walk(followlinks=False)`), and a visited-directory guard
  breaks NTFS junction / hard-link cycles — removing a potential infinite
  recursion on cyclic trees.

## [2.1.0] - 2026-12-10

### Added

- **External rule plugins.** Drop a TOML file into `.skillguard/rules/` to add
  project-specific checks (`id` / `title` / `description` / `remediation` /
  `severity` / `pattern`, optional `suffixes`) without recompiling. Custom
  rules run through the same pipeline as built-ins (reports, scoring, baseline
  fingerprints). IDs colliding with built-ins are rejected at load time.
- **`.skillguard.toml` project config.** `fail_on`, `baseline`, `ignore_rules`,
  `exclude` (merged with `--exclude`) and `[severity]` overrides (which also
  affect scoring and the gate). Discovered by walking up from the scan target;
  `--config` / `--no-config` to override.
- **Baseline files for existing findings.** `--update-baseline` records a
  fingerprint of every current finding; `--baseline` (or `baseline =` in the
  config) makes the CI gate fail only on findings **not** in the baseline.
  Fingerprints hash `rule_id + file + message + snippet` — deliberately without
  line numbers, so edits above a finding do not invalidate the baseline.
  Baselined findings are still reported, tagged `[baselined]`.
- CLI: `--ignore-rule <id>`, `--config`, `--no-config`, `--baseline`,
  `--update-baseline`; `rules` gained `--path` to list custom rules too.
- JSON reports: each finding carries `"baselined"`, totals gained `"new"` and
  `"baselined"` counts.

## [2.0.0] - 2026-12-09

### Changed

- **Rewritten in Rust.** The tool is now a single static binary with **zero
  runtime dependencies** — no Python, no pip, nothing to install alongside it.
  Behaviour is aligned with the v1.0.1 reference implementation line by line
  (verified by a 53-case port of the Python test-suite plus fixture-by-fixture
  report diffs across text / JSON / Markdown).
- Dependencies are compile-time only (`regex`, `encoding_rs`); release builds
  are LTO-optimised and stripped.
- CI moved from a Python matrix to a Rust matrix (ubuntu / windows / macos).

### Fixed

- Text report: `CRITICAL` findings were glued to the rule id
  (`CRITICALSEC001`) because the severity column was padded to the wrong
  width. The column is now 9 chars (`CRITICAL SEC001`).
- Reports on Windows no longer leak the `\\?\` verbatim path prefix.

### Removed

- The Python package (`skillguard/`), `pyproject.toml`, and the Python test
  suite (replaced by `tests/port_parity.rs`). The built-in frontmatter parser
  is now the only parser; the PyYAML extra is gone.

## [1.0.1] - 2026-12-06

### Fixed

- The built-in (no-PyYAML) frontmatter parser silently accepted malformed inline
  collections such as `foo: [unclosed`, while the PyYAML path raised. Both paths
  now raise `FrontmatterError`. This only surfaced on CI, where PyYAML is not
  installed.
- CI: pinned the Python 3.9 matrix cell to `ubuntu-22.04`. `ubuntu-latest`
  (Ubuntu 26.04) no longer ships a Python 3.9 build since 3.9 reached EOL.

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
- 67 unit tests covering the parser, every rule family, scoring, rendering and the CLI.

[2.1.2]: https://github.com/shmilycore/skillguard/releases/tag/v2.1.2
[2.1.1]: https://github.com/shmilycore/skillguard/releases/tag/v2.1.1
[2.1.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.1.0
[2.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.0
[1.0.1]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.1
[1.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.0
