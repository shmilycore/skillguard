# Contributing to skillguard

Thanks for your interest in making Agent Skills safer to ship.

## Ground rules

- By contributing you agree that your contribution is licensed under the [MIT License](LICENSE).
- Do not submit code copied from another project unless its license is MIT-compatible and you say so explicitly.
- Never commit real credentials, even "temporarily". Test fixtures must use obvious dummy values.
- Keep the tool **dependency-free** at runtime. Optional extras are fine (`skillguard[yaml]`), required third-party packages are not.

## Development setup

```bash
git clone <this repo>
cd skillguard
python -m unittest discover -s tests -t . -v
```

No virtual environment is strictly required, but one is recommended:

```bash
python -m venv .venv
source .venv/bin/activate   # Windows: .venv\Scripts\activate
python -m unittest discover -s tests -t . -v
```

## Run CI locally before pushing

**Always run the full CI suite before you push.** It is the same set of checks
GitHub Actions performs, and it takes a couple of seconds:

```bash
python scripts/ci.py
```

To make this automatic, install the bundled pre-push hook once:

```bash
git config core.hooksPath .githooks
```

From then on every `git push` runs `scripts/ci.py` first and refuses to push if
anything fails. In an emergency you can bypass it with `git push --no-verify`,
but please do not.

## Adding a rule

1. Pick the right module under `skillguard/rules/`:
   - `structure.py` — skill packaging / `SKILL.md` shape
   - `secrets.py` — credential leakage
   - `dangerous.py` — dangerous commands
   - `injection.py` — prompt injection & obfuscation
   - `consistency.py` — description-vs-implementation mismatches
2. Subclass `Rule`, give it a unique id (`SGRxxx` / `SECxxx` / `CONxxx`), a severity, a one-line `description` and an actionable `remediation`.
3. Register it in that module's `build()` function.
4. Add tests in `tests/test_rules.py`, ideally with **both** a positive hit and a false-positive guard.
5. Document the rule in the tables in `README.md` and `README.zh-CN.md`.
6. Add an entry to `CHANGELOG.md` under `## [Unreleased]`.

Rules must be deterministic and must not perform network I/O.

## Reporting false positives

Open an issue with:

- the `skillguard` version (`skillguard version`)
- the smallest snippet that reproduces the finding (redact any real secrets first!)
- why you believe it is a false positive

## Pull requests

- Keep PRs focused: one rule, one fix, or one doc change per PR where practical.
- All CI checks must pass: `python scripts/ci.py`
- New behaviour needs new tests.
- Match the existing code style (type hints, `from __future__ import annotations`, no runtime dependencies).

## Release checklist (maintainers)

1. Update `CHANGELOG.md` and `pyproject.toml` / `skillguard/__init__.py` versions.
2. Ensure CI is green on all supported Python versions.
3. Tag `vX.Y.Z` and publish.
