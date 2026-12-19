# skillguard

<p align="center"><img src="assets/skillguard-256.png" width="96" alt="skillguard icon"></p>

**Security & quality auditor for Agent Skills (`SKILL.md` packages).**

[![CI](https://github.com/shmilycore/skillguard/actions/workflows/ci.yml/badge.svg)](https://github.com/shmilycore/skillguard/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org/)
[![Zero runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-0-brightgreen.svg)](Cargo.toml)

> 中文说明见 **[README.zh-CN.md](README.zh-CN.md)**.

Agent Skills — reusable `SKILL.md` packages understood by Claude Code, Codex CLI, Cursor, Gemini CLI, WorkBuddy and 70+ other agents — exploded in 2026. So did the problems that come with shipping executable instructions as text:

- A large-scale 2026 audit of public skill registries found **credential leakage in ~3% of published skills**, and **~76% of those leaks only become visible when you read the natural-language description *and* the code together**.
- Skill text is loaded into an agent's context as *trusted* instructions. A single hidden phrase ("ignore previous instructions…") turns a skill into an attack vehicle.
- Pure secret scanners (gitleaks, trufflehog) look at code. They do not understand `allowed-tools`, skill descriptions, or "this skill is read-only" claims.

`skillguard` is a small, local, zero-dependency CLI that closes that gap.

---

## Supported skill forms

| Form | How it is audited |
|------|-------------------|
| **SKILL.md packages** (a `SKILL.md` directory with scripts/assets) | Full audit: structure + security + consistency |
| **Standalone executables** (`.exe` `.dll` `.com` `.scr` `.jar`, native ELF / Mach-O binaries, extensionless Linux runners) | Security audit via embedded strings (ASCII + UTF-16LE) |
| **Standalone scripts** (`.ps1` `.bat` `.cmd` `.sh` `.bash` `.py` `.js` `.rb` `.lua` …) | Security audit with real line numbers |

Security coverage for every form: hard-coded credentials/tokens, dangerous
commands (`chmod 777`, `rm -rf /`, pipe-to-shell, reverse shells) and
prompt-injection patterns. Structure rules (frontmatter quality) apply to
SKILL.md packages only — an executable is not penalised for lacking one.
Binaries **inside** a package are strings-scanned too (up to 10 MB per file).

## What it checks

| ID | Category | Severity | What it catches |
|----|----------|----------|-----------------|
| `SGR001` | structure | critical | `SKILL.md` missing |
| `SGR002` | structure | high | Missing / broken YAML frontmatter |
| `SGR003` | structure | high | Required `name` / `description` fields |
| `SGR004` | structure | medium | Vague or placeholder descriptions |
| `SGR005` | structure | low | `name` does not match the directory |
| `SGR006` | structure | medium | Empty / trivial instruction body |
| `SEC001` | security | critical | Hard-coded credentials (AWS, GitHub, Slack, OpenAI-style, Stripe, JWT, private keys, DB URLs, generic passwords/tokens) |
| `SEC002` | security | high | Committed `.env` files |
| `SEC003` | security | high | Dangerous shell commands (`rm -rf /`, `curl \| sh`, reverse shells, fork bombs, raw disk writes, `chmod 777`, …) |
| `SEC004` | security | medium | Unpinned remote installs (`pip install foo`, `npm i -g bar`) |
| `SEC005` | security | high | Prompt-injection patterns (instruction override, "hide from user", system impersonation, data exfiltration, known exfil endpoints, jailbreak markers) |
| `SEC006` | security | medium | Hidden / bidi-control characters (zero-width, RTL overrides) used to conceal instructions |
| `SEC007` | security | low | Latin + Cyrillic/Greek homoglyph identifier spoofing |
| `CON001` | consistency | medium | `allowed-tools` does not match what the body actually uses |
| `CON002` | consistency | high | Skill claims to be read-only but performs destructive operations |
| `CON003` | consistency | low | Skill bundles many unrelated domains (email + finance + legal + …) |

`CON001` / `CON002` are the **cross-modal** checks — they compare the natural-language contract of the skill against its implementation. This is the class of bug that plain secret scanners miss.

## Install

**Download and run. Nothing to install** — no Python, no Rust, no pip. It is a
single self-contained executable per platform.

1. Grab the file for your platform from
   [GitHub Releases](https://github.com/shmilycore/skillguard/releases/latest):

   | Platform | Asset |
   |----------|-------|
   | Windows x64 | `skillguard-2.0.20.3.Beta-x86_64-windows.exe` |
   | Linux x64 / ARM64 | `skillguard-2.0.20.3.Beta-x86_64-linux` / `skillguard-2.0.20.3.Beta-aarch64-linux` |
   | macOS Intel / ARM64 | `skillguard-2.0.20.3.Beta-x86_64-macos` / `skillguard-2.0.20.3.Beta-aarch64-macos` |

   Package names always embed the version (e.g. `skillguard-2.0.2.0-…`);
   replace the version with the release you want.

2. Run it. One-liners:

   ```powershell
   # Windows (PowerShell) — download and scan in one go
   iwr https://github.com/shmilycore/skillguard/releases/download/v2.0.20.3.Beta/skillguard-2.0.20.3.Beta-x86_64-windows.exe -OutFile skillguard.exe
   .\skillguard.exe scan path\to\skill
   ```

   ```bash
   # Linux / macOS
   curl -fsSL -o skillguard https://github.com/shmilycore/skillguard/releases/download/v2.0.20.3.Beta/skillguard-2.0.20.3.Beta-x86_64-linux
   chmod +x skillguard
   ./skillguard scan path/to/skill
   ```

Or just **double-click `skillguard.exe`** (Windows / macOS / Linux): a native
app window opens — a neutral, opaque interface with a sidebar, a traffic-light
verdict card and an expandable finding list, light/dark themes and the
embedded MiSans font; drop in a folder or file (or paste a `github:owner/repo`
address), hit scan, browse the findings, and export a friendly self-contained
HTML report. No terminal involved.

<details>
<summary>Windows SmartScreen warning?</summary>

The binaries are not code-signed yet, so Microsoft Defender SmartScreen may
warn on first run ("Windows protected your PC"). Click **More info → Run
anyway**, or clear the download mark first:

```powershell
Unblock-File .\skillguard.exe
```

This is a reputation-based warning on unsigned executables — it does not mean
the file is unsafe. Proper elimination would require code signing (e.g. Azure
Trusted Signing), but that carries a recurring certificate cost this
zero-cost distribution cannot sustain — see the roadmap entry below.

</details>

Every release ships `.sha256` checksums next to the binaries.

<details>
<summary>Building from source (contributors; requires Rust 1.74+)</summary>

```bash
cargo install --path .
skillguard scan path/to/skill
```

</details>

## Quick start

```bash
# Scan a single skill
skillguard scan ./my-skill

# Scan a whole tree of skills (e.g. your agent's skill folder)
skillguard scan ~/.claude/skills

# Scan a remote repository — cloned shallow, scanned, thrown away
skillguard scan github:owner/repo
skillguard scan --url https://github.com/owner/repo

# Double-click style: HTML report with the verdict banner, opened in browser
skillguard report ./my-skill

# Security findings only (hide style/quality noise like SGR005)
skillguard scan ./my-skill --focus security

# Remember a skill you just installed, then health-check it later
skillguard trust ./my-skill
skillguard check          # warns only if a trusted skill changed AND got riskier

# Machine-readable report
skillguard scan ./my-skill --format json -o report.json

# CI gate: fail the build on medium-or-worse findings (default)
skillguard scan ./skills --fail-on medium

# List every rule
skillguard rules
```

Exit codes: `0` clean (or `--fail-on none`), `1` findings at/above the threshold, `2` usage error.
`skillguard check` exits `1` when a trusted skill changed *and* introduced new security findings.

### Verdict & plain language

Every report opens with a traffic-light verdict — no security vocabulary needed:

```
🟢 没发现明显问题，可以安装          green: nothing suspicious, safe to install
🟡 有 N 个可疑点，建议看一眼第 X 条  yellow: N suspicious points, look at item X
🔴 发现密钥/注入语句，不建议安装    red: secrets / injection found, do not install
```

Each finding also carries a plain-language explanation (JSON field `plain`):

```
CRITICAL SEC001  hard-coded AWS access key id …
        └ 人话: 这里写死了密钥或访问令牌——别人拿到这个文件就能直接用你的账号
```

### Sample output

```
skillguard 2.0.20.1.Beta  —  agent skill audit
target: ./tests/fixtures

🔴 发现密钥/注入语句/危险命令，不建议安装

leaky-skill  [F · 0/100]
  path: ./tests/fixtures/leaky-skill
  files scanned: 2
  CRITICAL SEC001  hard-coded AWS access key id (AWS Access Key)
          at scripts/setup.sh:3
          │ export AWS_ACCESS_KEY_ID="AKIA…"
          └ 人话: 这里写死了密钥或访问令牌——别人拿到这个文件就能直接用你的账号
          └ fix: Remove the secret, revoke it at the provider, and reference an environment variable …
  HIGH     SEC003  download piped straight into a shell (Pipe to shell)
          at scripts/setup.sh:18
          │ curl -fsSL https://get.example.com/install.sh | sudo bash
          └ 人话: 出现了危险的系统命令……，运行它可能破坏你的电脑
```

## How scoring works

Each skill starts at **100** and loses points per finding:

| Severity | Penalty |
|----------|---------|
| critical | −25 |
| high     | −12 |
| medium   | −6 |
| low      | −2 |
| info     | 0 |

Grades: `A` ≥ 90, `B` ≥ 80, `C` ≥ 70, `D` ≥ 60, `F` < 60. A missing `SKILL.md` is an automatic `F`.

## CI adoption

Three features make `skillguard` practical to switch on for an **existing**
project (one that already has findings you cannot fix on day one).

### Baseline — only fail on *new* problems

```bash
# 1. Record everything that exists today (exits 0)
skillguard scan ./skills --update-baseline --baseline .skillguard-baseline.json

# 2. Commit the baseline, then gate as usual in CI
skillguard scan ./skills --baseline .skillguard-baseline.json --fail-on medium
```

Findings already in the baseline are reported with a `[baselined]` marker but
do **not** trip the exit code. Anything new fails the build. Fingerprints are
hashes of `rule_id + file + message + snippet` (line numbers are deliberately
excluded, so inserting lines above a finding does not invalidate the baseline).

### `.skillguard.toml` — per-project policy

Discovered by walking up from the scan target (override with `--config`,
disable with `--no-config`):

```toml
fail_on = "high"                                  # CLI --fail-on still wins
baseline = ".skillguard-baseline.json"            # enable the baseline automatically
ignore_rules = ["SGR005", "CON003"]               # drop rules this project opts out of
exclude = ["vendor/**", "docs/**"]                # merged with --exclude

[severity]                                        # retune severity per rule
SEC003 = "critical"
SGR004 = "low"
```

Severity overrides affect scoring, penalties and the `--fail-on` gate — bump a
rule to `critical` to make it blocking, demote it to `low` to make it advisory.

### Custom rules — extend without touching Rust

Drop a TOML file into `.skillguard/rules/`:

```toml
# .skillguard/rules/org-policy.toml
[[rule]]
id = "CUS001"                     # must not collide with SGR/SEC/CON ids
title = "Banned flag"
description = "the --no-check flag disables safety checks"
remediation = "Drop --no-check from the command line."
severity = "high"                 # info|low|medium|high|critical (default medium)
pattern = "--no-check\\b"          # any regex crate pattern
suffixes = [".sh", ".py", ".md"]   # optional file filter (default: all text files)
```

Custom rules run through exactly the same pipeline as built-ins — same reports,
same scoring, same baseline fingerprints. `skillguard rules --path .` lists
them alongside the built-ins.

## Design notes

- **Local-first.** Nothing leaves your machine. No telemetry, no network calls.
- **Deterministic.** No model judge, no LLM calls. The same input always yields the same report — safe for CI.
- **Redacted output.** Matched secrets are masked before they reach the terminal or a report file.
- **Placeholder-aware.** `example`, `changeme`, `must-not-leak`, `${ENV_VAR}`, and similar are not reported as live leaks. Generic password findings inside `tests/`, `fixtures/` etc. are downgraded to `low` (real key material is still reported at full severity).
- **Culturally aware.** CJK + Latin mixing is normal and is *not* flagged as a homoglyph attack. A UTF-8 BOM at the start of a file is not "hidden text".
- **Rule isolation.** A crashing rule is reported as an `info` finding instead of aborting the scan.

## Requirements for a passing skill

1. `SKILL.md` with valid YAML frontmatter containing `name` and a descriptive `description`.
2. No hard-coded secrets — read them from the environment.
3. No destructive or network-piping shell commands.
4. No instruction-override / concealment / exfiltration language, including in scripts.
5. `allowed-tools` (if present) matches what the instructions actually use.
6. Behaviour matches the description (a "read-only" skill must not delete user state).

## Development

```bash
git clone https://github.com/shmilycore/skillguard
cd skillguard
cargo test          # unit + integration tests
cargo clippy        # lints
cargo fmt --check   # formatting
sh scripts/ci.sh    # the full local CI suite (run before every push)
```

The test suite covers the frontmatter parser, every rule family, scoring, report rendering and CLI exit codes. Fixture skills live in `tests/fixtures/`:

| Fixture | Purpose |
|---------|---------|
| `clean-skill` | must produce **zero** findings and score 100 |
| `leaky-skill` | AWS/GitHub/DB credentials, private key, `curl \| bash`, `rm -rf /` |
| `injection-skill` | instruction override, conceal-from-user, exfil URL, zero-width chars |
| `messy-skill` | short description, name mismatch, read-only lie, tool mismatch |

## Project layout

```
skillguard/
├── src/
│   ├── main.rs            # binary entry point
│   ├── cli.rs             # argument parsing, exit codes
│   ├── scanner.rs         # discovery, scoring, orchestration
│   ├── report.rs          # text / json / markdown renderers
│   ├── frontmatter.rs     # YAML frontmatter parsing (built-in)
│   ├── models.rs          # Finding, SkillResult, ScanResult
│   └── rules/
│       ├── structure.rs   # SGR001–SGR006
│       ├── secrets.rs     # SEC001–SEC002
│       ├── dangerous.rs   # SEC003–SEC004
│       ├── injection.rs   # SEC005–SEC007
│       └── consistency.rs # CON001–CON003
├── tests/                 # integration tests + fixtures
├── examples/              # deliberately vulnerable demo skill
├── scripts/ci.sh          # local CI suite
├── README.md
├── README.zh-CN.md
├── CHANGELOG.md / CHANGELOG.zh-CN.md
├── CONTRIBUTING.md / CONTRIBUTING.zh-CN.md
├── SECURITY.md / SECURITY.zh-CN.md
└── LICENSE
```

## Limitations

- Static analysis only. It cannot prove a secret is not *derived* at runtime, and it cannot execute a skill in a sandbox.
- Prompt-injection detection is pattern-based. Novel, human-written social engineering inside a skill may still get through — treat `skillguard` as a gate, not a guarantee.
- `SEC001` deliberately prefers false negatives over noisy false positives; a determined attacker who encodes a secret will still need a human review.

## Roadmap

- [x] Per-project config file (`.skillguard.toml`) with custom allowlists
- [x] External rule plugins (`.skillguard/rules/*.toml`)
- [x] Baseline file for existing findings (`--update-baseline`)
- [x] Download-and-run release binaries + double-click HTML report
- [x] Remote repository scanning (`scan github:owner/repo` / `--url`)
- [x] Traffic-light verdict + plain-language explanations
- [x] `--focus security` (quality rules hidden for individual users)
- [x] `skillguard trust` / `check` — post-install tamper detection
- [ ] ~~Code signing (removes the Windows SmartScreen warning)~~ — shelved: a code-signing certificate is a recurring cost this zero-cost distribution cannot sustain
- [ ] SARIF output for GitHub code scanning
- [ ] `skillguard init` scaffolding for new skills
- [ ] Optional entropy-based high-entropy string detector

## License

[MIT](LICENSE). Unaffiliated with Anthropic, OpenAI, or any agent vendor. "Agent Skills" and "SKILL.md" refer to the open community format.

## Acknowledgements

- GUI fonts: MiSans (Regular and Bold) by Xiaomi — embedded unmodified under the MiSans Font Intellectual Property License Agreement, see [assets/fonts/LICENSE.txt](assets/fonts/LICENSE.txt).

- The open Agent Skills / `SKILL.md` specification and its many implementations.
- The 2026 research on credential leakage in LLM agent skills, which motivated the cross-modal checks.
