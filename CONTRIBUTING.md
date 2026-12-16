# Contributing to skillguard

Thanks for your interest in making Agent Skills safer to ship.

> 中文版见 **[CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)**.

## Ground rules

- By contributing you agree that your contribution is licensed under the [MIT License](LICENSE).
- Do not submit code copied from another project unless its license is MIT-compatible and you say so explicitly.
- Never commit real credentials, even "temporarily". Test fixtures must use obvious dummy values.
- Keep the tool **dependency-free at runtime**. Compile-time crates are fine (`regex`, `encoding_rs`), anything a user must install alongside the binary is not.

## Development setup

```bash
git clone https://github.com/shmilycore/skillguard
cd skillguard
cargo test          # unit + integration tests
```

Requires Rust 1.74+ ([rustup](https://rustup.rs/)).

## Run CI locally before pushing

**Always run the full CI suite before you push.** It is the same set of checks
GitHub Actions performs:

```bash
sh scripts/ci.sh
```

It runs `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, a
release build, and CLI smoke tests against the fixtures.

To make this automatic, install the bundled pre-push hook once:

```bash
git config core.hooksPath .githooks
```

From then on every `git push` runs `scripts/ci.sh` first and refuses to push if
anything fails. In an emergency you can bypass it with `git push --no-verify`,
but please do not.

## Adding a rule

1. Pick the right module under `src/rules/`:
   - `structure.rs` — skill packaging / `SKILL.md` shape
   - `secrets.rs` — credential leakage
   - `dangerous.rs` — dangerous commands
   - `injection.rs` — prompt injection & obfuscation
   - `consistency.rs` — description-vs-implementation mismatches
2. Add a check function and a `RuleDef` entry with a unique id
   (`SGRxxx` / `SECxxx` / `CONxxx`), a severity, a one-line `description`
   and an actionable `remediation`.
3. Register it in that module's `rules()` function.
4. Add tests in `tests/port_parity.rs`, ideally with **both** a positive hit
   and a false-positive guard.
5. Document the rule in the tables in `README.md` and `README.zh-CN.md`.
6. Add an entry to `CHANGELOG.md` **and** `CHANGELOG.zh-CN.md` under
   `## [Unreleased]`.

Rules must be deterministic and must not perform network I/O.

## Reporting false positives

Open an issue with:

- the `skillguard` version (`skillguard version`)
- the smallest snippet that reproduces the finding (redact any real secrets first!)
- why you believe it is a false positive

## Pull requests

- Keep PRs focused: one rule, one fix, or one doc change per PR where practical.
- **All CI checks must pass before pushing**: `sh scripts/ci.sh`.
- **Check the description files on every push.** After any change, go through
  `README.md`, `README.zh-CN.md`, `CHANGELOG.md`, `CHANGELOG.zh-CN.md`,
  `CONTRIBUTING.md`, `CONTRIBUTING.zh-CN.md`, `SECURITY.md`,
  `SECURITY.zh-CN.md` and the repository About description one by one and update
  whatever the change affects (version numbers, usage, feature lists, sample
  output). Never leave them stale.
- New behaviour needs new tests.
- Match the existing code style (`cargo fmt`, no clippy warnings, no new
  runtime dependencies).

## Release checklist (maintainers)

1. **Test every file one by one.** Walk through each file touched since the
   last release (code, docs, config, assets) and confirm it is correct and
   up to date — no file ships unverified. Then run the full suite
   (`sh scripts/ci.sh`, all tests green).
2. Update `CHANGELOG.md` and `CHANGELOG.zh-CN.md` and bump `version` in
   `Cargo.toml`; re-check every
   description file listed above.
3. Ensure CI is green on all platforms in the matrix.
4. Tag `vX.Y.Z` and publish a GitHub Release (the `Release binaries`
   workflow attaches the standalone executables automatically).
