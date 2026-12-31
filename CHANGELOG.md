# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.0.html).

Every release asset (binary package) carries the version in its file
name, e.g. `skillguard-2.0.20.2.Beta-x86_64-windows.exe`; historical
releases were renamed retroactively.

> 中文版见 **[CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md)**.

## [Unreleased]

## [2.0.20.0] - 2026-12-31

First stable release of the 2.0.20 line — it consolidates the three betas
below (2.0.20.1.Beta – 2.0.20.3.Beta) into one stable build.

### Highlights

- **Native GUI window.** Double-click opens a neutral, opaque interface —
  sidebar navigation, traffic-light verdict card, expandable finding list,
  light / dark themes, embedded MiSans font and transitions throughout.
  One egui code path for Windows, macOS and Linux.
- **Remote scanning** with `skillguard scan github:owner/repo`, a
  plain-language verdict and explanation for every finding, and
  `skillguard trust` / `check` fingerprints.
- **eframe / egui 0.38.1** — the macOS build compiles again on current
  stable Rust (the objc2 blocker is gone).
- **Security fixes** — the symlink escape is closed and the emoji / CJK
  crash in `split_lines_py` is fixed.

See the Beta entries below for the full detail.

## [2.0.20.3.Beta] - 2026-12-19 (pre-release)

### Changed

- **GUI rebuilt as a neutral, opaque interface.** The native window keeps the
  system title bar (native minimize / maximize / close buttons) and gets
  rounded corners and a system drop shadow on Windows 11; the window is no
  longer transparent, depth comes only from surface steps and hairlines, and
  the desktop no longer shows through. One graphite neutral ramp, three text
  roles and a single accent blue (used only for switches, focus rings and the
  worst skill's score bar); the traffic-light verdict card is the only
  high-saturation element on screen, and severity in the finding list uses
  muted semantic colours. The sidebar has Scan Report / High Risk / Low Risk /
  Statistics / History, plus a Reference section (Rule Library / Settings).
  The report page is a verdict card (traffic light, one-line conclusion,
  score, one mini-signal row per skill) + a segmented filter + a single list
  card with hairline rows; rows expand to show the plain-language
  explanation, snippet, remediation and rule id; search, sort (by severity /
  file / rule) and HTML export live in the top bar. Statistics is four number
  cards + a severity distribution bar chart + per-skill score bars; history
  rows carry a mini signal and one-click re-scan; the rule library lists the
  16 built-in rules; settings has three rows (theme / security-only / about).
  The scan page is a two-column layout with a sample report preview on the
  right, and empty states are left-aligned. Icons are one set at 18 px, 1.5
  stroke, in the text colour. The embedded font is MiSans (Regular and Bold,
  embedded unmodified, ~16 MB) with system CJK fonts as a fallback for rare
  glyphs. The redesign followed the unslop process (CC BY 4.0, Damir
  Sokolovsky / @heydamir).
- GUI mode on Windows no longer leaves a terminal window behind the app
  window: the console is detached at startup.
- **Transitions throughout the GUI.** Every state change is now explained by
  motion on one easing curve (`cubic-bezier(0.22, 1, 0.36, 1)`) and three
  durations: the window fades in once at start-up; each page's blocks fade in
  while rising a few pixels, staggered (at most six steps); a new result or a
  different filter / sort re-enters the list, and the rows added by "加载更多"
  enter after the ones already there; a row's detail opens inside the row
  while the rows below slide away; the sidebar selection is one pill that
  slides to the picked row; the filter and theme segments are one pill that
  slides; the sort menu fades in while it rises and its chevron turns over;
  buttons, rows, menu options, toggles and the search field fade their hover /
  press / focus states, and a pressed control shrinks slightly; light and dark
  cross-fade; the verdict lamp and score, the sidebar counts and the
  statistics figures move to their new values and the statistics bars grow
  from zero; toasts fade in and out. Nothing loops or bounces.
  `SKILLGUARD_GUI_SLOWMO=<factor>` stretches every duration, to inspect a
  transition frame by frame.
- **The GUI toolkit is now eframe / egui 0.38.1** (was 0.27.2), on winit 0.30.
  The renderer stays `glow` (0.38 switched its default to `wgpu`, so the
  default features are off and `glow` is named explicitly) and the minimum
  Rust version is 1.95. The interface is unchanged: the scroll-area edge fade,
  kinetic scrolling and hover fade-in that egui gained since 0.27 are switched
  off, so the transitions keep the one curve and three durations above; text
  is now shaped by the new backend, so glyphs and hairlines are slightly
  crisper.

### Fixed

- **White-on-white title bar.** With a transparent window and a blurred
  desktop the title bar was treated as transparent too, so the title text and
  the minimize / maximize / close buttons took their colours from the system
  theme and were nearly invisible on a light background. The window is opaque
  now and the caption colour and text colour follow the interface theme
  (light `#fafafa` / `#171717`, dark `#141514` / `#ededed`), so the title and
  the buttons are legible in both themes.
- The scroll area measures the page height from the top of the content
  instead of from the cursor, so the scan page no longer shows a stray
  scrollbar after a text field moves the cursor.
- Row text is elided against the width of the code column actually drawn, so
  it no longer overlaps the file location on the right.
- A target with no skills no longer gets a "safe to install" verdict; it now
  says that no skill was found.
- **Sort menu hidden behind the page body.** The menu hangs below the top
  bar but was painted before the scroll area, so the cards drew over it and
  only its top and bottom edges showed once the page was scrolled. It is
  painted last now, on top of the page.
- The sort button's label and chevron sit as one centred pair with the same
  padding on both sides, the button keeps the width of its widest label (the
  top bar no longer shifts when the sort order changes), and the menu's
  options line up with the label.
- The local-time helper `days_from_civil` is only used by the Windows clock
  path, so it was dead code on Linux and macOS and `cargo clippy --
  -D warnings` (the CI lint job runs it on Ubuntu) failed there. It is
  compiled on Windows only now; the Linux x86_64 and ARM64 targets lint
  clean.
- **A second white pill flashed in the sidebar while the selection slid.**
  Every semi-transparent colour was built with `Color32::from_rgba_unmultiplied`,
  which premultiplies in linear light, while the painter blends on
  gamma-encoded values — so a light fill at partial alpha came out brighter
  than both the fill and the surface under it. On the light theme a row's
  hover fill turned pure white as it faded in or out, which read as a second
  pill popping onto the clicked row and lingering on the row the pointer had
  just left. `with_alpha` now premultiplies in gamma space and `faded` scales
  a premultiplied colour as a whole, so every fade is a plain blend.
- **The sidebar pill flew back to the first row on the scan page.** With no
  row selected its position target fell back to the first row, so it slid
  there while fading out and slid in again from there on the next pick. It
  now stays where it was while hidden and reappears on the row that is
  picked.
- Hover and the other on/off states now leave on the mirror of the curve they
  enter on; the eased ramp was read backwards on the way out, so a hover fill
  lingered and then dropped off abruptly.
- **The macOS build no longer fails on current stable Rust.** `eframe 0.27`
  pulled `objc2 0.4.1` and `objc2 0.3.0-beta.3.patch-leaks.3` in through
  `winit`, `glutin` and `accesskit_macos`, and rustc 1.100 rejects both
  (`E0277` in the `Iterator` forwarding impls for `Ivar`). They were pinned by
  `eframe 0.27` and could not be upgraded on their own, so the toolkit is
  upgraded instead: eframe / egui 0.38.1 bring `objc2 0.5.3` and `0.6.5`,
  which compile on rustc 1.100. The patched copies under `vendor/` and the
  `[patch.crates-io]` section are gone. `cargo check` and `cargo clippy --
  -D warnings` pass for `aarch64-apple-darwin` and `x86_64-apple-darwin`.

## [2.0.20.2.Beta] - 2026-12-16 (pre-release)

### Changed

- **Double-click now opens a native GUI window** (Windows / macOS / Linux —
  one egui code path, no terminal involved): drag in a folder/file or paste
  `github:owner/repo`, a security-only toggle (on by default), scan on a
  background thread, then a traffic-light verdict card with score/grade,
  plain-language findings, one-click "open HTML report" and "trust this
  skill". Release builds are windowed-subsystem on Windows (no console
  flash); CLI commands keep their terminal behaviour via `AttachConsole`.
- **Warm-paper magazine redesign with light/dark themes.** Light mode is
  the default: paper-white background, hairline borders, serif display
  headings (embedded Noto Serif SC subset), restrained deep-amber accents,
  soft card shadows; dark mode is the warm-black counterpart, switchable
  in the header. All fonts embedded as GB2312-level subsets (Noto Sans SC
  for UI + Noto Serif SC for display, ~3.2 MB, SIL OFL 1.1) with system
  CJK fonts as a fallback for rare glyphs — consistent typography on every
  machine, no system-font lottery.

## [2.0.20.1.Beta] - 2026-12-15 (pre-release)

Beta aimed at individual users — this tag is published as a GitHub
**pre-release** and does not move the `latest` download links.

### Fixed

- **Symlink escape (security).** Scanning a hostile repository could follow
  file symlinks and read local files outside the repo — e.g. `docs.md ->
  ~/.ssh/id_rsa` inside a package, or a symlinked `SKILL.md` — leaking their
  contents into the report. Package file collection, standalone discovery and
  the `SKILL.md` reader now all refuse to follow symlinks (directories were
  already safe). This matters most for remote scanning (`scan
  github:owner/repo`), where the tree under audit is not yours.
- **`split_lines_py` no longer panics on emoji / CJK content.** It matched a
  bare `0x85` byte as the NEL line terminator, but in UTF-8 `0x85` is almost
  always a multi-byte character's continuation byte (e.g. ✅ U+2705 =
  `E2 9C 85`) — slicing there crashed with "byte index N is not a char
  boundary". U+0085 is now matched as its real two-byte form `C2 85`, like
  U+2028/9. Any README or script containing ✅ used to be enough to crash a
  scan (`skillguard scan github:anthropics/skills` was a real casualty).

### Added

- **Remote repository scanning.** `skillguard scan github:owner/repo` or
  `scan --url https://...` (also `report`): the repo is shallow-cloned into a
  temp directory, scanned, and deleted — "clone it yourself first" is gone.
  Needs `git`; local scanning stays dependency-free. Reports show the URL
  instead of the throw-away clone path.
- **Traffic-light verdict + plain language.** Every report opens with one
  line a non-engineer can act on: green "nothing suspicious, safe to
  install", yellow "N suspicious points, look at item X", red "secrets /
  injection found, do not install". Each finding now carries a plain-language
  explanation (new JSON field `plain`) next to its rule id — e.g. "this skill
  hard-codes somebody's API key". Rendered in text, Markdown, JSON and the
  HTML report banner.
- **`--focus security|quality|all`.** `scan` still reports everything (CI
  unchanged), but `report` and the double-click flow default to
  `security` — quality/consistency nits (SGR/CON) no longer drown out the
  signal for individual users.
- **`skillguard trust <path>` / `skillguard check`.** Record a fingerprint
  (content hash + the security findings already present) right after
  installing a skill; `check` later warns only when the skill was modified
  *and* the change introduced new security findings — a lightweight
  supply-chain tripwire for personal installs. Store lives in
  `~/.skillguard/trust.json` (override with `SKILLGUARD_TRUST_STORE`).

## [2.0.10.0] - 2026-12-13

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
  executables (Windows x64 / Linux x64+ARM64 / macOS Intel+ARM64),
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

## [2.0.3.0] - 2026-12-10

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

## [2.0.2.0] - 2026-12-10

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

## [2.0.0.0] - 2026-12-09

### Changed

- **Rewritten in Rust.** The tool is now a single static binary with **zero
  runtime dependencies** — no Python, no pip, nothing to install alongside it.
  Behaviour is aligned with the v1.0.1.0 reference implementation line by line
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

## [1.0.1.0] - 2026-12-06

### Fixed

- The built-in (no-PyYAML) frontmatter parser silently accepted malformed inline
  collections such as `foo: [unclosed`, while the PyYAML path raised. Both paths
  now raise `FrontmatterError`. This only surfaced on CI, where PyYAML is not
  installed.
- CI: pinned the Python 3.9 matrix cell to `ubuntu-22.04`. `ubuntu-latest`
  (Ubuntu 26.04) no longer ships a Python 3.9 build since 3.9 reached EOL.

## [1.0.0.0] - 2026-12-06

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

[2.0.20.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.0
[2.0.20.3.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.3.Beta
[2.0.20.2.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.2.Beta
[2.0.20.1.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.1.Beta
[2.0.10.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.10.0
[2.0.3.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.3.0
[2.0.2.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.2.0
[2.0.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.0.0
[1.0.1.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.1.0
[1.0.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.0.0
