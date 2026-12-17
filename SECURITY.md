# Security Policy

> 中文版见 **[SECURITY.zh-CN.md](SECURITY.zh-CN.md)**.

## Supported versions

| Version | Supported |
|---------|-----------|
| 2.0.2.x.Beta | ✅ (beta) |
| 2.0.10.0 | ✅ |
| 2.0.3.0 / 2.0.2.0 / 2.0.0.0 | ✅ |
| 1.0.x.0 | ❌ (EOL — Python implementation, superseded by 2.x.x.0) |

## What counts as a security issue

`skillguard` is a **defensive** tool: it reads local files and prints a report. Please report anything that would let a malicious *skill package* (rather than a malicious user of the CLI) compromise the person running the scan. Examples:

- Path traversal or arbitrary file read outside the scanned target
- Code execution triggered by parsing a crafted `SKILL.md` / script
- Unsafe deserialization in frontmatter parsing
- Report output that unsafely renders untrusted skill content (e.g. terminal escape injection)
- A secret from the scanned tree appearing unredacted in output

## Out of scope

- False positives / false negatives in the detection rules (please open a normal issue instead)
- Findings inside the deliberately vulnerable example skill in `examples/`
- Anything requiring the attacker to already control the machine running `skillguard`

## Reporting a vulnerability

Please **do not** open a public GitHub issue for security problems.

1. Use GitHub's **Private Vulnerability Reporting** on this repository (Security → Report a vulnerability), or
2. Email the maintainers listed in the repository's security advisory contact.

Include:

- `skillguard version`
- OS and how you installed it (release binary / `cargo install`)
- A minimal reproducer (a crafted skill directory is ideal)
- Impact you expect

You should get an acknowledgement within 7 days. If a fix is accepted we will credit you in the release notes unless you ask us not to.

## Hardening notes for users

- Run `skillguard` as an unprivileged user.
- Treat any skill it flags as untrusted until a human has reviewed it.
- `skillguard` never executes skill code, but *the agent you install the skill into will* — so keep using this tool as a gate before installation.
